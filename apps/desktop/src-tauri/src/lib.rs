// <wtl> project: orca | file: apps/desktop/src-tauri/src/lib.rs | author: watchthelight </wtl>
//! The Orca desktop shell: two windows and the commands their pages may call.
//!
//! The small `splash` window is on screen first and shows how far startup has come. Once it has
//! drawn itself the `main` window is created hidden, and it is shown when every stage in
//! [`startup`] has completed. Which window may call which command is set in `capabilities/`,
//! and `build.rs` makes that binding.
//!
//! A Pod belongs to the shell, not to the page ([`pod`]). While the window is in one, closing
//! the window hides it and the Pod goes on. The tray icon brings the window back and says how
//! the Pod stands ([`tray`]), and quitting from there is asked about first. A page hears nothing
//! about its window going out of sight, so the shell tells it ([`page_seen`]).
//!
//! In a Pod the main window can be the compact player: the same window and page, made small
//! and kept above other windows when asked ([`compact`]).
//!
//! One copy of Orca runs at a time. A second start hands over what it was started with and
//! ends, and the first copy comes to the front. That is how an `orca://` link that was opened
//! in a browser or a chat reaches the window ([`opened_link`]).

pub mod accounts;
pub mod avatar;
mod compact;
pub mod cover;
mod diag;
mod discord;
pub mod friends;
pub mod library;
pub mod players;
pub mod pod;
mod scheme;
mod short_link;
mod skymap;
pub mod startup;
mod tray;
mod update;
mod webcontrol;

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::ipc::Response;
use tauri::utils::config::WindowConfig;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindowBuilder, WindowEvent};

use accounts::Accounts;
use compact::Compact;
use orca_protocol::invite::{Invitation, MAX_LINK_CHARS};
use pod::Pods;
use startup::{FailedStep, Next, Snapshot, Stage, Tracker};

const MAIN: &str = "main";
const SPLASH: &str = "splash";
/// Event that carries a [`Snapshot`] to the pages whenever startup moves.
const PROGRESS: &str = "startup-progress";
/// Event that tells the page somebody chose Quit while the window is in a Pod. The page asks
/// before anything ends.
const QUIT_ASKED: &str = "quit-asked";
/// Event that tells the page its window was asked to close during a Pod, for the first time
/// in this run. The window stays where it is, so the page can say once that Orca goes on in
/// the tray. The page answers with an ordinary close, and that one hides the window.
const CLOSE_ASKED: &str = "close-asked";

/// Event that tells the page an invitation link was opened outside Orca. It carries nothing:
/// the page asks for the link with `take_invitation`.
const INVITATION_OPENED: &str = "invitation-opened";

/// Shared by the commands, the window hooks and the supervisor thread, and read once more by
/// [`run`] when the last window is gone.
#[derive(Debug)]
struct Shell {
    launched: Instant,
    tracker: Mutex<Tracker>,
    changed: Condvar,
}

impl Shell {
    /// The tracker holds plain values, so it is still good after a panic elsewhere.
    fn tracker(&self) -> MutexGuard<'_, Tracker> {
        self.tracker.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Apply one change and wake the supervisor. Returns the new snapshot when there is news
    /// for the pages.
    fn update(&self, change: impl FnOnce(&mut Tracker, Duration)) -> Option<Snapshot> {
        let mut tracker = self.tracker();
        let before = tracker.revision();
        change(&mut tracker, self.launched.elapsed());
        let news = (tracker.revision() != before).then(|| tracker.snapshot());
        drop(tracker);
        self.changed.notify_all();
        news
    }
}

/// The invitation link somebody opened outside Orca, kept until the page takes it. A later
/// link replaces one that was not taken.
#[derive(Debug, Default)]
struct Opened(Mutex<Option<String>>);

impl Opened {
    fn put(&self, link: String) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(link);
    }

    fn take(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The invitation link among the arguments Orca was started with, the program's own name left
/// out, if there is one.
///
/// When somebody opens an `orca://` address, Windows starts Orca with that address as an
/// argument. Whoever wrote the address chose every byte of it, and any program on the computer
/// can start Orca with any arguments. So an argument counts only when the invitation grammar
/// accepts the whole of it as an `orca:` link, and no other argument means anything to Orca.
/// Nothing is looked up or contacted here. The link goes into the join field, and joining
/// waits for the button.
fn opened_link(arguments: impl IntoIterator<Item = String>) -> Option<String> {
    arguments.into_iter().find_map(|argument| {
        let text = argument.trim();
        let is_link = text.len() <= MAX_LINK_CHARS
            && text.get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("orca:"))
            && Invitation::parse(text).is_ok();
        is_link.then(|| text.to_owned())
    })
}

/// A second start of Orca: a link was opened outside it, or it was started again while it sat
/// in the tray. That start ends without making a window, and what it was started with arrives
/// here as a window message. Any program of the same person can send such a message, so the
/// arguments are trusted no more than those of a first start.
fn second_start(app: &AppHandle, arguments: Vec<String>) {
    // The first argument is the program's own path.
    if let Some(link) = opened_link(arguments.into_iter().skip(1)) {
        app.state::<Opened>().put(link);
        // The link holds the invitation's secret, so it is not written to the log.
        if let Err(error) = app.emit(INVITATION_OPENED, ()) {
            log::warn!(target: "orca::shell", "could not tell the page about an opened link: {error}");
        }
    }
    show_main(app);
}

/// What the interface shows about this build. Every value is read at run time.
#[derive(Debug, Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    debug_build: bool,
    protocol: String,
    protocol_minor: u16,
    /// Version of the WebView2 runtime drawing the windows, if it could be read.
    webview: Option<String>,
    startup: Snapshot,
}

/// The loading window asks where startup stands, once, after it began to listen for changes.
#[tauri::command]
fn startup_state(shell: State<'_, Arc<Shell>>) -> Snapshot {
    shell.tracker().snapshot()
}

/// The loading page has laid out its first state. WebView2 may withhold frame callbacks
/// while hidden, so the separate paint report comes only after this window is visible.
#[tauri::command]
fn splash_ready(app: AppHandle) -> Result<(), String> {
    if !app.state::<Arc<Shell>>().tracker().is_revealed()
        && let Some(splash) = app.get_webview_window(SPLASH)
    {
        splash.show().map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// The loading window has drawn a frame with that state on it. The main window is not created
/// before this, so the stages that follow are seen as they complete.
#[tauri::command]
fn splash_painted(app: AppHandle) {
    let news = app.state::<Arc<Shell>>().update(|tracker, now| {
        tracker.splash_painted(now);
    });
    announce(&app, news);
}

/// The interface built its screen. This is the last startup stage.
#[tauri::command]
fn interface_ready(app: AppHandle) {
    if dev_fault("ORCA_DEV_HOLD_INTERFACE") {
        return;
    }
    advance(&app, Stage::Interface);
}

/// The button the loading window offers when startup stalls or fails. [`run`] turns a failed
/// start into a failure code, whatever is asked for here.
#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn app_info(shell: State<'_, Arc<Shell>>) -> AppInfo {
    AppInfo {
        name: "Orca",
        version: env!("CARGO_PKG_VERSION"),
        debug_build: cfg!(debug_assertions),
        protocol: String::from_utf8_lossy(orca_protocol::ALPN_POD).into_owned(),
        protocol_minor: orca_protocol::MINOR,
        webview: tauri::webview_version().ok(),
        startup: shell.tracker().snapshot(),
    }
}

/// Which players are open, for the music player choice. Reading the two lists blocks for a few
/// milliseconds, so this runs off the main thread.
#[tauri::command]
async fn player_status() -> Result<Vec<players::PlayerStatus>, String> {
    players::status_with_ports().await
}

/// The "Open Spotify" and "Open TIDAL" buttons.
#[tauri::command]
async fn open_player(player: players::Player) -> Result<(), String> {
    players::open(player).await
}

/// The "Restart Spotify" and "Restart TIDAL" buttons: close the player and start it with its
/// debugging port, so that Orca can load exact tracks through the player's page.
#[tauri::command]
async fn restart_player(player: players::Player) -> Result<(), String> {
    players::restart(player).await
}

#[tauri::command]
async fn pod_create(
    app: AppHandle,
    pods: State<'_, Pods>,
    player: players::Player,
    name: String,
    hue: u16,
) -> Result<(), pod::StartFailure> {
    pods.start(&app, player, name, hue, None).await
}

#[tauri::command]
async fn pod_join(
    app: AppHandle,
    pods: State<'_, Pods>,
    player: players::Player,
    name: String,
    hue: u16,
    invitation: String,
) -> Result<(), pod::StartFailure> {
    pods.start(&app, player, name, hue, Some(invitation)).await
}

/// Everything the page asks of its Pod goes through here. The engine answers each request,
/// and a refusal comes back with its reason.
#[tauri::command]
async fn pod_command(
    pods: State<'_, Pods>,
    command: orca_engine::Command,
) -> Result<(), orca_engine::Refusal> {
    pods.command(command).await
}

/// The Pod as it stands, for a page that has just loaded. Changes arrive as events after that.
#[tauri::command]
async fn pod_view(pods: State<'_, Pods>) -> Result<Option<orca_engine::PodView>, ()> {
    Ok(pods.view().await)
}

#[tauri::command]
async fn pod_telemetry(pods: State<'_, Pods>) -> Result<Option<orca_engine::Telemetry>, ()> {
    Ok(pods.telemetry().await)
}

#[tauri::command]
async fn pod_reach(pods: State<'_, Pods>) -> Result<Option<pod::Reach>, ()> {
    Ok(pods.reach().await)
}

/// Removes what Orca keeps about which track on one service is which on the other, and says
/// how many files that was. Refused during a Pod, whose resolver holds the matches in memory
/// and would write them out again.
#[tauri::command]
fn clear_matches(app: AppHandle, pods: State<'_, Pods>) -> Result<u32, String> {
    if pods.live() {
        return Err("in_pod".to_owned());
    }
    let folder = pod::cache_folder(&app).ok_or("Orca's data folder cannot be opened")?;
    pod::forget_matches(&folder).map_err(|error| error.to_string())
}

/// Read or change only the installed copy's desktop shortcut.
#[tauri::command]
fn desktop_shortcut(enabled: Option<bool>) -> Result<Option<bool>, String> {
    orca_install::desktop_shortcut(enabled).map_err(|error| error.to_string())
}

/// "Check for updates": asks the release page whether a newer version is published.
#[tauri::command]
async fn update_check(updates: State<'_, update::Updates>) -> Result<update::UpdateState, String> {
    update::check(&updates).await
}

/// Installs the version the last check found and starts Orca again. During a Pod it is refused
/// with `in_pod` until the person has said yes to ending the Pod (`end_pod`), which the page asks:
/// "Updating will end the current Pod. Are you sure?"
#[tauri::command]
async fn update_install(
    app: AppHandle,
    updates: State<'_, update::Updates>,
    pods: State<'_, Pods>,
    end_pod: Option<bool>,
) -> Result<(), String> {
    if pods.live() {
        if end_pod != Some(true) {
            return Err("in_pod".to_owned());
        }
        log::info!(target: "orca::update", "ending the Pod to update, as asked");
        pods.close().await;
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            app.state::<friends::Friends>().pod_closed(&app),
        )
        .await;
    }
    update::install(&app, &updates).await?;
    restart_after_update(&app)
}

/// Whether friends are on, what is shown, and the Orca id.
#[tauri::command]
fn friends_state(friends: State<'_, friends::Friends>) -> friends::FriendsState {
    friends.state()
}

/// Turns friends, online status and the Pod listing on or off, with the name and color to show.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn friends_set(
    app: AppHandle,
    friends: State<'_, friends::Friends>,
    on: bool,
    show_online: bool,
    list_pod: bool,
    share_stats: Option<bool>,
    name: String,
    hue: u16,
) -> Result<friends::FriendsState, String> {
    friends.set(&app, on, show_online, list_pod, share_stats, name, hue).await
}

/// One friend's page: time together as the service keeps it and as this computer counted it.
#[tauri::command]
async fn friends_stats(
    friends: State<'_, friends::Friends>,
    id: String,
) -> Result<friends::FriendStats, String> {
    friends.stats(&id).await
}

/// The Friends tab's header: this month's Pod time and the friend of the month.
#[tauri::command]
async fn friends_summary(
    friends: State<'_, friends::Friends>,
) -> Result<friends::FriendsSummary, String> {
    friends.summary().await
}

/// Deletes the Orca id and everything the service and this computer hold about it.
#[tauri::command]
async fn friends_forget(friends: State<'_, friends::Friends>) -> Result<(), String> {
    friends.forget().await
}

/// Friends, with the time spent together, and requests both ways.
#[tauri::command]
async fn friends_list(
    friends: State<'_, friends::Friends>,
) -> Result<friends::FriendsPage, String> {
    friends.list().await
}

/// A new friend code, good for a day.
#[tauri::command]
async fn friends_code(
    friends: State<'_, friends::Friends>,
) -> Result<orca_friends::FriendCode, String> {
    friends.code().await
}

/// Asks to be friends, by a code someone gave or by the id of someone in the Pod.
#[tauri::command]
async fn friends_ask(
    friends: State<'_, friends::Friends>,
    code: Option<String>,
    id: Option<String>,
) -> Result<orca_friends::Asked, String> {
    friends.ask(code, id).await
}

/// Accepts or declines a friend request.
#[tauri::command]
async fn friends_answer(
    friends: State<'_, friends::Friends>,
    id: String,
    accept: bool,
) -> Result<(), String> {
    friends.answer(&id, accept).await
}

/// Ends a friendship, or takes back a request.
#[tauri::command]
async fn friends_remove(friends: State<'_, friends::Friends>, id: String) -> Result<(), String> {
    friends.remove(&id).await
}

/// A friend's picture, or a listed host's. An empty answer means there is none.
#[tauri::command]
async fn friends_picture(
    friends: State<'_, friends::Friends>,
    id: String,
) -> Result<Response, String> {
    friends.picture(&id).await.map(Response::new)
}

/// The Pods their hosts listed under Join a Pod.
#[tauri::command]
async fn listed_pods(
    friends: State<'_, friends::Friends>,
) -> Result<Vec<orca_friends::ListedPod>, String> {
    friends.listed().await
}

/// The invitation of a listed Pod. Joining with it asks the host.
#[tauri::command]
async fn listed_ask(friends: State<'_, friends::Friends>, host: String) -> Result<String, String> {
    friends.ask_to_join(&host).await
}

/// The argument that tells a new copy of Orca which copy it replaces after an update.
const AFTER_UPDATE: &str = "--after-update=";

/// Starts the new version and ends this one. The new copy is told this copy's process id and
/// waits for it to end before it builds its window: two copies holding the window's browser at
/// the same time made the new one fail to start (WebView2 0x8007139F).
fn restart_after_update(app: &AppHandle) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    std::process::Command::new(program)
        .arg(format!("{AFTER_UPDATE}{}", std::process::id()))
        .spawn()
        .map_err(|error| format!("the new version did not start: {error}"))?;
    app.cleanup_before_exit();
    std::process::exit(0)
}

/// When started by an update, waits for the copy it replaces to end, for ten seconds at most.
fn wait_for_replaced_copy() {
    let pid = std::env::args_os()
        .filter_map(|argument| argument.into_string().ok())
        .find_map(|argument| argument.strip_prefix(AFTER_UPDATE)?.parse::<u32>().ok());
    if let Some(pid) = pid {
        let ended = orca_diag::wait_for_exit(pid, Duration::from_secs(10));
        log::info!(target: "orca::update", "started by an update; the copy before ended: {ended}");
    }
}

/// The file with Orca's license and those of everything built into it. The installer puts it
/// next to the program, and a release build also carries it inside.
const NOTICES: &str = "THIRD-PARTY-NOTICES.txt";

/// More than the file can hold: it was 431 KB at version 0.1.0.
const MAX_NOTICES_BYTES: u64 = 4 * 1024 * 1024;

/// The license texts, for the settings to show. `missing` when this copy came without the
/// file, as the program without an installer does.
#[tauri::command]
fn license_notices(app: AppHandle) -> Result<String, String> {
    let mut places = Vec::new();
    if let Ok(folder) = app.path().resource_dir() {
        places.push(folder.join(NOTICES));
    }
    // A development build reads what `scripts/notices/build.mjs` last wrote, if anything.
    #[cfg(debug_assertions)]
    places.push(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/notices")
            .join(NOTICES),
    );
    for place in places {
        let Ok(facts) = std::fs::metadata(&place) else { continue };
        if !facts.is_file() || facts.len() > MAX_NOTICES_BYTES {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&place) {
            return Ok(text);
        }
    }
    // The copy built into the program (build.rs): the release's Orca.exe runs without an
    // installer, and the update replaces only the program.
    #[cfg(orca_notices)]
    return Ok(include_str!(env!("ORCA_NOTICES_FILE")).to_owned());
    #[cfg(not(orca_notices))]
    Err("missing".to_owned())
}

/// Whether a service's library can be shown, and whether a new sign-in is needed first.
#[tauri::command]
async fn library_state(
    accounts: State<'_, Accounts>,
    player: players::Player,
) -> Result<library::LibraryState, ()> {
    Ok(accounts.library_state(player).await)
}

/// The listener's playlists at a service, a page at a time.
#[tauri::command]
async fn library_playlists(
    accounts: State<'_, Accounts>,
    player: players::Player,
    from: Option<String>,
) -> Result<library::ShelfPage, library::LibraryFailure> {
    accounts.playlists(player, from).await
}

/// The albums the listener saved at a service, a page at a time.
#[tauri::command]
async fn library_albums(
    accounts: State<'_, Accounts>,
    player: players::Player,
    from: Option<String>,
) -> Result<library::ShelfPage, library::LibraryFailure> {
    accounts.albums(player, from).await
}

/// The tracks of a playlist, an album or the liked songs, a page at a time.
#[tauri::command]
async fn library_tracks(
    accounts: State<'_, Accounts>,
    player: players::Player,
    kind: orca_catalog::ShelfKind,
    id: String,
    from: Option<String>,
) -> Result<library::TrackPage, library::LibraryFailure> {
    accounts.shelf_tracks(player, kind, id, from).await
}

/// Tracks, albums and artists for a search text, on the listener's own sign-in.
#[tauri::command]
async fn library_find(
    accounts: State<'_, Accounts>,
    player: players::Player,
    query: String,
) -> Result<library::Found, library::LibraryFailure> {
    orca_diag::usage::count(|counts| counts.searches += 1);
    accounts.find(player, query).await
}

/// An artist's page.
#[tauri::command]
async fn library_artist(
    accounts: State<'_, Accounts>,
    player: players::Player,
    id: String,
) -> Result<library::Artist, library::LibraryFailure> {
    accounts.artist(player, id).await
}

/// Which of these tracks the listener liked.
#[tauri::command]
async fn library_liked(
    accounts: State<'_, Accounts>,
    player: players::Player,
    ids: Vec<String>,
) -> Result<Vec<bool>, library::LibraryFailure> {
    accounts.liked(player, ids).await
}

/// Likes a track, or takes the like back. Only on the listener's press.
#[tauri::command]
async fn library_like(
    accounts: State<'_, Accounts>,
    player: players::Player,
    id: String,
    on: bool,
) -> Result<(), library::LibraryFailure> {
    accounts.like(player, id, on).await
}

/// Adds tracks to one of the listener's playlists. Only on the listener's press.
#[tauri::command]
async fn library_add(
    accounts: State<'_, Accounts>,
    player: players::Player,
    playlist: String,
    ids: Vec<String>,
) -> Result<(), library::LibraryFailure> {
    accounts.add_to_playlist(player, playlist, ids).await
}
/// How the sign-in to each music service stands. Spotify and YouTube Music have none in Orca:
/// each counts as signed in while its window runs with the port Orca opens (decision 0015,
/// decision 0020).
#[tauri::command]
async fn accounts(accounts: State<'_, Accounts>) -> Result<Vec<accounts::Account>, ()> {
    let mut list = accounts.list();
    for account in list.iter_mut().filter(|account| account.through_player) {
        account.signed_in = orca_players::attach::reachable(account.player.kind()).await;
    }
    Ok(list)
}

/// Opens a service's sign-in page in the browser and waits for it, three minutes at most.
#[tauri::command]
async fn account_sign_in(
    accounts: State<'_, Accounts>,
    player: players::Player,
) -> Result<(), accounts::SignInFailure> {
    accounts.sign_in(player).await
}

/// How the Discord sign-in (for the Discord picture) stands.
#[tauri::command]
fn discord_account(accounts: State<'_, Accounts>) -> accounts::DiscordAccount {
    accounts.discord_state()
}

/// Opens Discord's sign-in page in the browser, asking for `identify` only, and waits for it.
#[tauri::command]
async fn discord_sign_in(accounts: State<'_, Accounts>) -> Result<(), accounts::SignInFailure> {
    accounts.discord_sign_in().await
}

/// Forgets the Discord sign-in. The kept picture stays.
#[tauri::command]
async fn discord_sign_out(accounts: State<'_, Accounts>) -> Result<(), String> {
    accounts.discord_sign_out().await
}

/// The listener's Discord picture as Discord has it now, as the original file. Fails as
/// `account_picture` does.
#[tauri::command]
async fn discord_picture(accounts: State<'_, Accounts>) -> Result<Response, String> {
    use orca_catalog::PictureError;
    accounts.discord_picture().await.map(Response::new).map_err(|error| match error {
        PictureError::NotSignedIn => "not_signed_in".to_owned(),
        PictureError::NeedsSignInAgain => "sign_in_again".to_owned(),
        PictureError::NoPicture => "no_picture".to_owned(),
        PictureError::PlayerClosed => "player_closed".to_owned(),
        PictureError::Network(why) => format!("network: {why}"),
    })
}

/// Ends the wait of a sign-in that was started.
#[tauri::command]
fn account_cancel(accounts: State<'_, Accounts>) {
    accounts.cancel();
}

/// Forgets the listener at a service.
#[tauri::command]
async fn account_sign_out(
    accounts: State<'_, Accounts>,
    player: players::Player,
) -> Result<(), String> {
    accounts.sign_out(player).await
}

/// The profile picture of the listener's account at a service, as the original file. Fails with
/// `not_signed_in`, `sign_in_again` (the kept TIDAL sign-in lacks the scope for it),
/// `no_picture` or `network: <why>`.
#[tauri::command]
async fn account_picture(
    accounts: State<'_, Accounts>,
    player: players::Player,
) -> Result<Response, String> {
    use orca_catalog::PictureError;
    accounts.picture(player).await.map(Response::new).map_err(|error| match error {
        PictureError::NotSignedIn => "not_signed_in".to_owned(),
        PictureError::NeedsSignInAgain => "sign_in_again".to_owned(),
        PictureError::NoPicture => "no_picture".to_owned(),
        PictureError::PlayerClosed => "player_closed".to_owned(),
        PictureError::Network(why) => format!("network: {why}"),
    })
}

/// Keeps the picture the person chose, already shrunk by the page to a small WebP. The bytes are
/// the raw request body and the service it came from (`spotify` or `tidal`) is the `source`
/// header.
#[tauri::command]
fn avatar_save(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("the picture must be sent as bytes".to_owned());
    };
    let source = request
        .headers()
        .get("source")
        .and_then(|value| value.to_str().ok())
        .and_then(avatar::Source::parse)
        .ok_or_else(|| "the source is spotify, tidal or discord".to_owned())?;
    avatar::save(&app, source, bytes)
}

/// The kept picture and the service it came from, or nothing.
#[tauri::command]
fn avatar_get(app: AppHandle) -> Option<avatar::Saved> {
    avatar::get(&app)
}

/// Removes the kept picture.
#[tauri::command]
fn avatar_clear(app: AppHandle) -> Result<(), String> {
    avatar::clear(&app)
}

/// The named sets of sync values and their ranges.
/// A line from the page for Orca's log: an error the page caught, mostly. Cut to 2000
/// characters; the log scrubs it like every other line.
#[tauri::command]
fn log_page(level: String, message: String) {
    let message: String = message.chars().take(2000).collect();
    orca_diag::logfile::page(&level, &message);
}

/// What "Send logs" would send, for the window to show first.
#[tauri::command]
fn logs_preview() -> diag::LogsPreview {
    diag::logs_preview()
}

/// Sends the log with what the listener typed. Gives back the service's reference.
#[tauri::command]
async fn logs_send(note: String, reply_to: String) -> Result<String, String> {
    diag::logs_send(diag::Typed { note, reply_to }).await
}

/// The oldest note about an earlier run that ended badly, if there is one.
#[tauri::command]
fn crash_pending() -> Option<orca_diag::crash::Note> {
    diag::crash_pending()
}

/// Sends a crash note with what the listener typed, then removes it.
#[tauri::command]
async fn crash_send(
    id: String,
    note: String,
    reply_to: String,
    with_log: bool,
) -> Result<String, String> {
    diag::crash_send(id, diag::Typed { note, reply_to }, with_log).await
}

/// Throws a crash note away unsent.
#[tauri::command]
fn crash_forget(id: String) {
    diag::crash_forget(&id);
}

/// Whether the usage counts are on, and what the next report would hold.
#[tauri::command]
fn usage_state() -> diag::UsageState {
    diag::usage_state()
}

/// Switches the usage counts on or off.
#[tauri::command]
fn usage_set(on: bool) {
    diag::usage_set(on);
}

/// The app's look, for the phone of Web Control to wear (webcontrol.rs, `theme_of`).
#[tauri::command]
fn web_control_theme(control: State<'_, webcontrol::WebControl>, theme: serde_json::Value) {
    control.set_theme(&theme);
}

/// Orca in Discord's activity status (discord.rs): what the page wants shown.
#[tauri::command]
fn discord_set(discord: State<'_, discord::Discord>, on: bool, pod: Option<(u8, u8)>) {
    discord.set(discord::Wanted { on, pod });
}

/// Whether this copy can show Orca in Discord, and whether Discord has it now.
#[tauri::command]
fn discord_state(discord: State<'_, discord::Discord>) -> discord::DiscordState {
    discord.state()
}

/// The few addresses outside Orca the page may open, by name: the artist of the picture in the
/// intro, and a new email to Orca's support. Anything else is refused, so a page can never open
/// an address of its own choosing.
const PAGES: &[(&str, &str)] =
    &[("artist", "https://sobakazmiy.bsky.social"), ("support", "mailto:orca@watchthelight.org")];

#[tauri::command(async)]
fn open_page(page: String) -> Result<(), String> {
    let (_, address) =
        PAGES.iter().find(|(name, _)| *name == page).ok_or("not a page Orca opens")?;
    accounts::open_in_browser(address)
}

/// The short form of the Pod's invitation link, for `Copy link`. Leaves the sealed invitation
/// with the report service (short_link.rs). The page falls back to the long link on an error.
#[tauri::command]
async fn link_shorten(
    shortened: State<'_, short_link::Shortened>,
    link: String,
) -> Result<String, String> {
    shortened.shorten(&link).await
}

#[tauri::command]
fn sync_presets() -> pod::Presets {
    pod::Presets::get()
}

/// Leaves or ends the Pod and forgets it, so the window is free for another.
#[tauri::command]
async fn pod_close(app: AppHandle, pods: State<'_, Pods>) -> Result<(), ()> {
    pods.close().await;
    // Web Control is a remote for the Pod, so it stops when the Pod ends.
    app.state::<webcontrol::WebControl>().stop().await;
    // The service is told on its own task, so leaving never waits for it.
    tauri::async_runtime::spawn(
        async move { app.state::<friends::Friends>().pod_closed(&app).await },
    );
    Ok(())
}

/// Turns Web Control on: starts the local server and returns the address and token for the QR
/// code (docs/decisions/0016-web-control-from-a-phone.md).
#[tauri::command]
async fn webcontrol_start(
    app: AppHandle,
    control: State<'_, webcontrol::WebControl>,
    mode: webcontrol::Mode,
) -> Result<webcontrol::Opened, String> {
    control.start(app.clone(), mode).await
}

/// Turns Web Control off.
#[tauri::command]
async fn webcontrol_stop(control: State<'_, webcontrol::WebControl>) -> Result<(), ()> {
    control.stop().await;
    Ok(())
}

/// What Web Control is serving now, if it is on.
#[tauri::command]
async fn webcontrol_opened(
    control: State<'_, webcontrol::WebControl>,
) -> Result<Option<webcontrol::Opened>, ()> {
    Ok(control.opened().await)
}

/// The computer's own latitude and longitude from the Windows location service, for the live sky
/// (docs/design/live-sky.md). It is read here and handed to the interface, which keeps it on this
/// computer and never sends it. Fails with a reason the interface shows when location is off or
/// not allowed for apps, so the listener can set a place by hand instead.
#[tauri::command]
async fn sky_locate() -> Result<[f64; 2], String> {
    use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};

    // The reasons are codes. The interface has the words (strings/settings.ts, skyLocateFailed).
    let failed = |_| "unavailable".to_string();
    let access = Geolocator::RequestAccessAsync().map_err(failed)?.await.map_err(failed)?;
    if access != GeolocationAccessStatus::Allowed {
        return Err("off".to_string());
    }
    let locator = Geolocator::new().map_err(failed)?;
    let position = locator.GetGeopositionAsync().map_err(failed)?.await.map_err(failed)?;
    let point =
        position.Coordinate().and_then(|c| c.Point()).and_then(|p| p.Position()).map_err(failed)?;
    Ok([point.Latitude, point.Longitude])
}

#[tauri::command]
async fn track_search(
    pods: State<'_, Pods>,
    query: String,
) -> Result<Vec<pod::Hit>, pod::FindFailure> {
    orca_diag::usage::count(|counts| counts.searches += 1);
    pods.search(&query).await
}

#[tauri::command]
async fn track_link(pods: State<'_, Pods>, text: String) -> Result<pod::Linked, pod::FindFailure> {
    orca_diag::usage::count(|counts| counts.links_pasted += 1);
    pods.link(&text).await
}

/// The bytes of a cover from a music service's image host.
#[tauri::command]
async fn cover(pods: State<'_, Pods>, address: String) -> Result<Response, String> {
    pods.cover(&address).await.map(Response::new)
}

/// The bytes of the night sky's finer map for a window that needs `level` (skymap.rs), once the
/// work started at launch has the maps on disk. Empty when no finer map is needed or held.
#[tauri::command]
async fn sky_map(maps: State<'_, skymap::SkyMaps>, level: u32) -> Result<Response, String> {
    skymap::map(maps.inner().clone(), level).await.map(Response::new)
}

/// The bytes of the cover the player shows with `title`. An empty answer means there is none.
#[tauri::command(async)]
fn player_cover(player: players::Player, title: String) -> Result<Response, String> {
    Ok(Response::new(cover::shown(player, &title)?.unwrap_or_default()))
}

/// The page's answer to [`QUIT_ASKED`]: leave or end the Pod, then quit.
#[tauri::command]
async fn quit_orca(app: AppHandle, pods: State<'_, Pods>) -> Result<(), ()> {
    pods.close().await;
    let friends = app.state::<friends::Friends>();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), friends.pod_closed(&app)).await;
    app.exit(0);
    Ok(())
}

/// The invitation link that was opened outside Orca, handed out once. The page asks when it
/// starts and whenever [`INVITATION_OPENED`] reaches it.
#[tauri::command]
fn take_invitation(opened: State<'_, Opened>) -> Option<String> {
    opened.take()
}

/// The main window as the compact player, and as the full window again ([`compact`]). `on_top`
/// keeps the compact player above other windows; `glide` moves the window there over a moment.
/// It runs off the main thread, which has to stay free to move the window along the way.
#[tauri::command]
async fn compact_player(
    app: AppHandle,
    on: bool,
    on_top: bool,
    glide: Option<bool>,
) -> Result<(), String> {
    let window = app.get_webview_window(MAIN).ok_or("Orca has no main window")?;
    if on {
        orca_diag::usage::count(|counts| counts.compact_player += 1);
    }
    let glide = glide.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Compact>().set(&window, on, on_top, glide).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Whether the page was asked about closing its window during a Pod in this run
/// ([`CLOSE_ASKED`]). It is asked once, so a page that does not answer cannot keep the window
/// open: the next close hides it.
#[derive(Debug, Default)]
struct CloseAsked(AtomicBool);

/// What the page of the main window was last told about being seen. It starts as seen, which
/// is what a page takes for granted.
#[derive(Debug)]
struct Seen(AtomicBool);

impl Default for Seen {
    fn default() -> Self {
        Self(AtomicBool::new(true))
    }
}

/// Tells the page of the main window whether anybody can see it.
///
/// The browser under the page hears nothing about the window around it. In a window that sits
/// in the tray or is minimized, the page would go on calling itself visible, draw frames for
/// nobody and keep its timers at full pace. Told that it is out of sight, the browser stops
/// drawing and slows the timers, and the page stops looking for the music players. The Pod
/// itself runs in the shell and is not touched by this. The page is told only when the answer
/// changes, because resize events come by the dozen.
fn page_seen(app: &AppHandle, seen: bool) {
    if app.state::<Seen>().0.swap(seen, Ordering::SeqCst) == seen {
        return;
    }
    let Some(main) = app.get_webview_window(MAIN) else { return };
    let page: &tauri::Webview = main.as_ref();
    let told = if seen { page.show() } else { page.hide() };
    if let Err(error) = told {
        log::warn!(target: "orca::shell", "could not tell the page whether it is seen: {error}");
    }
}

/// Brings the main window back from the tray or from behind other windows. While Orca is still
/// starting, the main window has not been shown yet and is not shown early: the loading window
/// comes to the front in its place.
fn show_main(app: &AppHandle) {
    let revealed = app.state::<Arc<Shell>>().tracker().is_revealed();
    if revealed {
        page_seen(app, true);
    }
    if let Some(window) = app.get_webview_window(if revealed { MAIN } else { SPLASH }) {
        // A second launch or tray click must not expose the empty loading page.
        if !revealed && !window.is_visible().unwrap_or(false) {
            return;
        }
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Quit was chosen on the tray icon. In a Pod the page asks first, because quitting ends the
/// Pod for the other person too.
fn quit_from_tray(app: &AppHandle) {
    if app.state::<Pods>().live() {
        show_main(app);
        if let Err(error) = app.emit(QUIT_ASKED, ()) {
            log::warn!(target: "orca::shell", "could not ask about quitting: {error}");
        }
    } else {
        app.exit(0);
    }
}

/// A run of Orca that was ended while a track loaded left the player muted in the Windows
/// volume mixer. This start takes that off. Off the main thread, because it talks to the
/// audio session API.
fn undo_leftover_mutes(app: &AppHandle) {
    let Some(folder) = pod::cache_folder(app) else { return };
    for player in orca_players::undo_leftover_mutes(&folder) {
        log::info!(target: "orca::shell", "took off the mute an earlier run left on {player:?}");
    }
}

/// Fault switches, for looking at the stall and failure notices on a real window. They exist in
/// debug builds only: a release build never reads them.
///
/// - `ORCA_DEV_HOLD_INTERFACE`: the interface's report is ignored, so the last stage stays open.
/// - `ORCA_DEV_FAIL_MAIN`: the main window is not created, as if the system had refused it.
#[cfg(debug_assertions)]
fn dev_fault(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

#[cfg(not(debug_assertions))]
fn dev_fault(_name: &str) -> bool {
    false
}

/// `ORCA_DEV_MANY`: this copy runs next to others. Without it a second start hands over its
/// arguments and ends, as in every release build. The end-to-end script runs two copies on one
/// computer and sets it. Debug builds only: a release build never reads it.
#[cfg(debug_assertions)]
fn dev_many() -> bool {
    std::env::var_os("ORCA_DEV_MANY").is_some()
}

#[cfg(not(debug_assertions))]
fn dev_many() -> bool {
    false
}

/// Switches for looking at one screen at one size on a real window. Debug builds only.
///
/// - `ORCA_DEV_LAB=<state>`: open the design laboratory at that state. The laboratory is part
///   of the development server's pages only, so this does nothing with the built pages.
/// - `ORCA_DEV_SIZE=<width>x<height>`: the window's size in logical pixels. A size below the
///   least the window allows lowers that least, so the compact player's size can be asked for.
/// - `ORCA_DEV_AT=<x>,<y>`: where the window's corner goes, to pick a display.
#[cfg(debug_assertions)]
fn dev_window(config: &mut WindowConfig) {
    fn pair(name: &str, separator: char) -> Option<(f64, f64)> {
        let value = std::env::var(name).ok()?;
        let (first, second) = value.split_once(separator)?;
        Some((first.trim().parse().ok()?, second.trim().parse().ok()?))
    }
    if let Ok(state) = std::env::var("ORCA_DEV_LAB")
        && !state.is_empty()
        && state.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_=&.,".contains(&byte))
    {
        config.url = tauri::WebviewUrl::App(format!("index.html?lab={state}").into());
    }
    if let Some((width, height)) = pair("ORCA_DEV_SIZE", 'x') {
        config.width = width;
        config.height = height;
        config.min_width = config.min_width.map(|least| least.min(width));
        config.min_height = config.min_height.map(|least| least.min(height));
    }
    if let Some((x, y)) = pair("ORCA_DEV_AT", ',') {
        config.x = Some(x);
        config.y = Some(y);
        config.center = false;
    }
}

#[cfg(not(debug_assertions))]
fn dev_window(_config: &mut WindowConfig) {}

/// The arguments Orca gives the WebView's browser, in every build.
///
/// The first two are what the WebView library passes when it is given none, so nothing else
/// about the windows changes. Compare them with the library's when it is updated.
///
/// The next two stop requests the browser makes by itself. Without them the WebView2 runtime
/// under Orca fetched a configuration from Microsoft on its first start, and a minute after
/// every start asked Microsoft's update service for browser components and downloaded them
/// into Orca's profile (docs/evidence/network). Orca's pages come with the program and load
/// nothing from the network, so none of that is of use to them.
/// `--disable-background-networking` stopped the first and `--disable-component-update` the
/// second, each measured alone.
///
/// `--no-proxy-server` is there for the same reason. A browser that may use a proxy looks for
/// one at every start by asking the local network for a machine called `wpad`, and whoever
/// answers to that name gets to hand it a script. The windows have nothing to fetch, so they
/// need no proxy and do not ask.
///
/// Microsoft lists `no-proxy-server` among the WebView2 switches and documents neither of the
/// other two, and says of all switches that they can change. If a later runtime stops
/// honouring one, the requests it stopped come back and nothing else changes.
/// `scripts/probes/net-surface.ps1` and the net log of a debug build show whether they still
/// work.
///
/// The last one is about drawing and not about the network. The browser takes the rate it
/// draws at from the main display, so a window on a 165 Hz display next to a 60 Hz main one
/// got 60 pictures a second. With the feature `UseCompositorClockVSyncInterval` it takes the
/// rate from Windows' compositor, and the same window got 165 (docs/design/sun-dial-frames.md,
/// on the owner's word of 2026-12-14). It is a feature of the browser that Microsoft does not
/// document. If a later runtime drops it the windows draw at the main display's rate again
/// and nothing else changes: `scripts/motion/dial-profile.mjs <port> <folder> idle` shows
/// the rate.
const BROWSER_ARGUMENTS: &str = "--autoplay-policy=no-user-gesture-required \
     --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
     --disable-background-networking --disable-component-update --no-proxy-server \
     --enable-features=UseCompositorClockVSyncInterval";

/// Whether an address is one of the pages that come with the program: the page server's for a
/// build that loads its pages from there, the program's own otherwise.
fn own_page(url: &tauri::Url, from_page_server: bool) -> bool {
    let address = (url.scheme(), url.host_str(), url.port());
    if from_page_server {
        address == ("http", Some("localhost"), Some(1420))
    } else {
        address == ("https", Some("tauri.localhost"), None)
    }
}

/// Keeps every window on Orca's own pages. The pages hold no link that leads away, so this
/// only stops what was never meant: a link or a file dropped on a window, or a page that some
/// fault made to change its address. A page from elsewhere would have no commands (they are
/// granted to the program's own pages only), but it would sit in Orca's window and look like
/// Orca. A request for a new window is refused already, which is Tauri's default.
fn own_pages() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("own-pages")
        .on_navigation(|_, url| own_page(url, cfg!(dev)))
        .js_init_script_on_all_frames(NO_PEER_CONNECTIONS)
        .build()
}

/// Takes WebRTC's peer connection away from every document before a script of the document
/// runs, in the window's page and in every frame inside it.
///
/// A peer connection sends packets to a bare address. The pages' policy does not cover that
/// (`connect-src` is about requests), and the rule under which no name resolves does not
/// either, because no name is looked up. Orca's pages make no peer connection. This is for
/// script that got into a page some other way: it could have sent out what the page can read.
///
/// Measured with `scripts/probes/webrtc-leave.mjs` on WebView2 159 (docs/evidence/network):
/// before, packets arrived from the page and from frames it made. Three other ways were tried
/// first and changed nothing there: `webrtc 'block'` in the policy, and the browser arguments
/// `--force-webrtc-ip-handling-policy=disable_non_proxied_udp` and
/// `--disable-blink-features=PeerConnection`.
///
/// The browser still has WebRTC. What is gone is the only door to it that a page has, and the
/// probe is how to see that it stays shut on a later runtime.
const NO_PEER_CONNECTIONS: &str = r#"(() => {
  for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection"]) {
    try {
      Object.defineProperty(globalThis, name, {
        value: undefined,
        writable: false,
        configurable: false,
        enumerable: false,
      });
    } catch (_) {
      try {
        delete globalThis[name];
      } catch (_) {}
    }
  }
})();"#;

/// One more argument, kept apart because it differs between builds: the browser may look up
/// no name. Every address a page could ask for then leads nowhere, and the browser's own
/// network stack sends nothing to another computer. Orca's windows never needed it to: the
/// pages and their questions to the shell are answered inside the program, and a cover reaches
/// a page as bytes from the shell.
///
/// Measured with `scripts/probes/leave-page.mjs`: a window that was asked to go to another
/// site sent one request there before the guard above stopped it. With this argument the
/// request finds no address, for a name and for a bare address alike, and no connection is
/// made. The questions that fall out of a closing window end the same way
/// (docs/architecture/threat-model.md).
///
/// This is Chromium's switch. Microsoft does not list it for WebView2, so the caution in the
/// comment on `BROWSER_ARGUMENTS` goes for it too.
const NO_NAMES: &str = " --host-resolver-rules=\"MAP * ~NOTFOUND\"";

/// The same for a build that loads its pages from the page server on this computer.
const NO_NAMES_BUT_THE_PAGE_SERVER: &str =
    " --host-resolver-rules=\"MAP * ~NOTFOUND , EXCLUDE localhost\"";

/// Gives every window the browser's arguments. The windows of one process share a browser, and
/// a browser takes one set of arguments.
fn browser_arguments(config: &mut tauri::Config) {
    let mut arguments = String::from(BROWSER_ARGUMENTS);
    arguments.push_str(if cfg!(dev) { NO_NAMES_BUT_THE_PAGE_SERVER } else { NO_NAMES });
    dev_browser(&mut arguments);
    for window in &mut config.app.windows {
        window.additional_browser_args = Some(arguments.clone());
    }
}

/// Switches that add arguments for the WebView's browser. Debug builds only: a release build
/// never reads them.
///
/// - `ORCA_DEV_DEBUG_PORT=<port>` opens the WebView's debugging port on the loopback address,
///   so that a test can click and type in Orca's own windows (scripts/e2e). No build opens the
///   port unless it is asked to.
/// - `ORCA_DEV_NET_LOG=<file>` has the browser write every request it makes to that file, its
///   own requests as well as the pages', in Chromium's net log format. That format leaves
///   cookies and credentials out unless it is asked for them, and nothing here asks.
#[cfg(debug_assertions)]
fn dev_browser(arguments: &mut String) {
    let port = std::env::var("ORCA_DEV_DEBUG_PORT").ok().and_then(|text| text.parse::<u16>().ok());
    if let Some(port) = port.filter(|port| *port >= 1024) {
        arguments.push_str(&format!(" --remote-debugging-port={port}"));
    }
    // One argument, so no blank and no quote: the browser splits its command line on those.
    if let Ok(file) = std::env::var("ORCA_DEV_NET_LOG")
        && !file.is_empty()
        && !file.contains(|c: char| c.is_whitespace() || c == '"')
    {
        arguments.push_str(&format!(" --log-net-log={file}"));
    }
}

#[cfg(not(debug_assertions))]
fn dev_browser(_arguments: &mut String) {}

fn advance(app: &AppHandle, stage: Stage) {
    let news = app.state::<Arc<Shell>>().update(|tracker, now| {
        tracker.complete(stage, now);
    });
    announce(app, news);
}

fn announce(app: &AppHandle, news: Option<Snapshot>) {
    let Some(snapshot) = news else { return };
    if let Err(error) = app.emit(PROGRESS, snapshot) {
        log::warn!(target: "orca::shell", "could not send startup progress: {error}");
    }
}

/// Startup cannot go on. The tracker decides whether a loading window can say so.
fn fail(app: &AppHandle, step: FailedStep, detail: String) {
    log::warn!(target: "orca::shell", "could not start: {} ({detail})", step.id());
    let news = app.state::<Arc<Shell>>().update(|tracker, _| {
        tracker.fail(step, detail);
    });
    announce(app, news);
}

/// Runs on its own thread from setup until the main window is up. All decisions are the
/// tracker's. This loop only waits, passes news on and carries out what the tracker asks for.
fn supervise(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>();
    let mut tracker = shell.tracker();
    loop {
        let now = shell.launched.elapsed();
        let before = tracker.revision();
        let next = tracker.tick(now);
        let news = (tracker.revision() != before).then(|| tracker.snapshot());
        // The lock is held from the decision into the wait, so no change can slip in between
        // the two. It is given up before anything that touches a window: those calls run on
        // the main thread, which takes this lock in its own hooks and commands.
        if let (Next::Wait { until }, None) = (next, &news) {
            tracker = match until {
                Some(until) => {
                    let wait = until.saturating_sub(now);
                    shell
                        .changed
                        .wait_timeout(tracker, wait)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
                None => shell.changed.wait(tracker).unwrap_or_else(PoisonError::into_inner),
            };
            continue;
        }
        drop(tracker);
        announce(app, news);
        match next {
            Next::Wait { .. } => {}
            Next::OpenMain => open_main(app),
            Next::Reveal => reveal(app),
            Next::Quit { failed } => {
                app.exit(i32::from(failed));
                return;
            }
            Next::Done => return,
        }
        tracker = shell.tracker();
    }
}

/// Create the main window as `tauri.conf.json` describes it. It starts hidden and begins to
/// load the interface at once.
fn open_main(app: &AppHandle) {
    if let Err(detail) = try_open_main(app) {
        fail(app, FailedStep::OpenMain, detail);
    }
}

fn try_open_main(app: &AppHandle) -> Result<(), String> {
    if dev_fault("ORCA_DEV_FAIL_MAIN") {
        return Err("a development switch asked for this failure".into());
    }
    let described = app.config().app.windows.iter().find(|window| window.label == MAIN);
    let mut config = described.ok_or("this build describes no main window")?.clone();
    dev_window(&mut config);
    app.state::<Compact>().created_with(config.min_width.zip(config.min_height));
    WebviewWindowBuilder::from_config(app, &config)
        .and_then(WebviewWindowBuilder::build)
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Show the main window, then close the loading window. If the main window cannot be shown the
/// loading window stays, so that it can say so.
fn reveal(app: &AppHandle) {
    let shown = match app.get_webview_window(MAIN) {
        Some(main) => main.show().map(|()| {
            // Focus is a courtesy. A refusal by the window manager is not a startup failure.
            let _ = main.set_focus();
        }),
        None => Err(tauri::Error::WindowNotFound),
    };
    if let Err(error) = shown {
        fail(app, FailedStep::ShowMain, error.to_string());
        return;
    }
    let news = app.state::<Arc<Shell>>().update(|tracker, now| {
        tracker.revealed(now);
    });
    if let Some(splash) = app.get_webview_window(SPLASH) {
        // A loading window that will not close stays where the person can close it by hand.
        let _ = splash.close();
    }
    if let Some(snapshot) = &news
        && let Ok(line) = serde_json::to_string(snapshot)
    {
        // One line per start for whoever is measuring. It holds stage times only.
        log::info!(target: "orca::shell", "startup {line}");
    }
    announce(app, news);
}

/// Build the shell and run it until the last window closes. `launched` is the first thing
/// `main` reads, so the startup times count from there.
pub fn run(launched: Instant) -> ExitCode {
    // The log and the crash notes first, so that whatever happens next is written down.
    diag::start();
    wait_for_replaced_copy();
    // What an update left beside the program, now that the old program no longer runs.
    update::clear_leftover();
    let shell =
        Arc::new(Shell { launched, tracker: Mutex::new(Tracker::new()), changed: Condvar::new() });
    let mut context = tauri::generate_context!();
    browser_arguments(context.config_mut());
    let opened = Opened::default();
    // An argument that is not valid Unicode is no link, and `std::env::args` would end the
    // program over one.
    let arguments = std::env::args_os().skip(1).filter_map(|argument| argument.into_string().ok());
    if let Some(link) = opened_link(arguments) {
        opened.put(link);
    }
    let mut builder = tauri::Builder::default();
    if !dev_many() {
        // First among the plugins: a second start ends inside this one. Tauri sets its plugins
        // up before it makes any window, so that start shows nothing and opens no browser.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, arguments, _folder| {
            second_start(app, arguments);
        }));
    }
    let built = builder
        .manage(Arc::clone(&shell))
        .manage(Pods::default())
        .manage(short_link::Shortened::default())
        .manage(opened)
        .manage(Seen::default())
        .manage(skymap::SkyMaps::default())
        .manage(CloseAsked::default())
        .manage(Accounts::open(pod::dev_quiet_accounts()))
        .manage(Compact::default())
        .manage(friends::Friends::default())
        .manage(discord::Discord::default())
        .manage(update::Updates::default())
        .manage(webcontrol::WebControl::new())
        .plugin(own_pages())
        .invoke_handler(tauri::generate_handler![
            startup_state,
            splash_ready,
            splash_painted,
            interface_ready,
            quit_app,
            app_info,
            player_status,
            open_player,
            restart_player,
            desktop_shortcut,
            update_check,
            update_install,
            pod_create,
            pod_join,
            pod_command,
            pod_view,
            pod_telemetry,
            pod_reach,
            pod_close,
            webcontrol_start,
            webcontrol_stop,
            webcontrol_opened,
            sky_locate,
            track_search,
            track_link,
            cover,
            player_cover,
            sky_map,
            quit_orca,
            sync_presets,
            take_invitation,
            compact_player,
            clear_matches,
            license_notices,
            accounts,
            account_sign_in,
            account_cancel,
            account_sign_out,
            library_state,
            library_playlists,
            library_albums,
            library_tracks,
            library_find,
            library_artist,
            library_liked,
            library_like,
            library_add,
            friends_state,
            friends_set,
            friends_forget,
            friends_stats,
            friends_summary,
            friends_list,
            friends_code,
            friends_ask,
            friends_answer,
            friends_remove,
            friends_picture,
            listed_pods,
            listed_ask,
            log_page,
            logs_preview,
            logs_send,
            crash_pending,
            crash_send,
            crash_forget,
            usage_state,
            usage_set,
            web_control_theme,
            discord_set,
            discord_state,
            discord_account,
            discord_sign_in,
            discord_sign_out,
            discord_picture,
            open_page,
            link_shorten,
            account_picture,
            avatar_save,
            avatar_get,
            avatar_clear
        ])
        .on_page_load(|webview, payload| {
            let app = webview.app_handle();
            match (webview.label(), payload.event()) {
                (MAIN, PageLoadEvent::Started) => advance(app, Stage::Request),
                (MAIN, PageLoadEvent::Finished) => advance(app, Stage::Page),
                _ => {}
            }
        })
        .on_window_event(|window, event| match (window.label(), event) {
            (SPLASH, WindowEvent::Destroyed) => {
                window
                    .app_handle()
                    .state::<Arc<Shell>>()
                    .update(|tracker, _| tracker.splash_closed());
            }
            // Closing the window does not end a Pod. The window goes out of sight and the
            // tray icon brings it back. The first close of a run goes to the page, which
            // says so once to somebody who has not read it yet and then closes again.
            (MAIN, WindowEvent::CloseRequested { api, .. })
                if window.app_handle().state::<Pods>().live() =>
            {
                api.prevent_close();
                let app = window.app_handle();
                let first = !app.state::<CloseAsked>().0.swap(true, Ordering::SeqCst);
                if !(first && app.emit(CLOSE_ASKED, ()).is_ok()) {
                    page_seen(app, false);
                    let _ = window.hide();
                }
            }
            // Minimizing a window and bringing it back both arrive as a resize. The size that
            // comes with it is the page's and does not change, so the window is asked. A
            // window that is hidden reports sizes too, and stays out of sight.
            (MAIN, WindowEvent::Resized(_)) => {
                if window.is_minimized().unwrap_or(false) {
                    page_seen(window.app_handle(), false);
                } else if window.is_visible().unwrap_or(false) {
                    page_seen(window.app_handle(), true);
                }
            }
            _ => {}
        })
        .setup(|app| {
            // Only a first start gets here: a second one ended in the plugin above.
            scheme::register();
            if let Err(error) = tray::build(app) {
                // Without the icon a hidden window could not be reached again, and the close
                // handler above would strand a Pod. Better not to start.
                return Err(format!("the tray icon could not be made: {error}").into());
            }
            app.state::<friends::Friends>().open(app.handle());
            tauri::async_runtime::spawn(friends::run(app.handle().clone()));
            app.state::<discord::Discord>().start();
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("orca-startup".into())
                .spawn(move || supervise(&handle))?;
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("orca-leftover-mute".into())
                .spawn(move || undo_leftover_mutes(&handle))?;
            // Before any window is shown, so the finer sky map is on disk before the sky can be
            // turned to night (skymap.rs). A first start waits for it in the loading window.
            let sky = app.handle().clone();
            skymap::start(app.handle(), app.state::<Arc<Shell>>().launched, move || {
                advance(&sky, Stage::Sky);
            });
            advance(app.handle(), Stage::Shell);
            diag::send_usage_later();
            diag::dev_crash();
            Ok(())
        })
        .build(context);
    let app = match built {
        Ok(app) => app,
        Err(error) => {
            log::warn!(target: "orca::shell", "could not start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let code = app.run_return(|_, _| {});
    // Closing the last window ends the loop with a zero, also when that window was the loading
    // window saying that startup failed. A start that failed is reported as one.
    if code != 0 || shell.tracker().has_failed() { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

#[cfg(test)]
mod tests {
    use super::{opened_link, own_page};

    fn link_in(arguments: &[&str]) -> Option<String> {
        opened_link(arguments.iter().map(|argument| (*argument).to_owned()))
    }

    #[test]
    fn only_a_whole_invitation_link_counts_among_the_arguments() {
        assert_eq!(link_in(&["orca://join/K7VX4P"]).as_deref(), Some("orca://join/K7VX4P"));
        assert_eq!(link_in(&["ORCA://join/k7vx4p/"]).as_deref(), Some("ORCA://join/k7vx4p/"));
        assert_eq!(
            link_in(&["--flag", " orca://join/K7VX4P ", "orca://join/AAAAAA"]).as_deref(),
            Some("orca://join/K7VX4P")
        );
        let long = format!("orca://join/{}", "A".repeat(400));
        for not_a_link in [
            "",
            "K7VX4P",
            "https://example.org/join#K7VX4P",
            "orca://open/K7VX4P",
            "orca://join/K7VX4P?x=1",
            "orca://join/K7VX4P\" --flag",
            "orca://join/K7VX4P|--flag",
            "orca://join/../../Windows",
            "orca:K7VX4P",
            "orc",
            long.as_str(),
        ] {
            assert_eq!(link_in(&[not_a_link]), None, "{not_a_link}");
        }
        assert_eq!(link_in(&[]), None);
    }

    fn page(address: &str, from_page_server: bool) -> bool {
        own_page(&address.parse().expect("an address"), from_page_server)
    }

    #[test]
    fn a_window_stays_on_the_pages_that_came_with_its_build() {
        assert!(page("https://tauri.localhost/index.html", false));
        assert!(page("https://tauri.localhost/splash.html", false));
        assert!(page("http://localhost:1420/", true));
        for elsewhere in [
            "http://tauri.localhost/index.html",
            "https://tauri.localhost:8443/",
            "https://tauri.localhost.example.org/",
            "https://example.org/",
            "http://localhost:1420/",
            "file:///C:/page.html",
            "data:text/html,page",
            "about:blank",
        ] {
            assert!(!page(elsewhere, false), "{elsewhere}");
        }
        for elsewhere in ["https://tauri.localhost/", "http://localhost:1421/", "http://localhost/"]
        {
            assert!(!page(elsewhere, true), "{elsewhere}");
        }
    }
}
