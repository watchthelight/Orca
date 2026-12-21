// <wtl> project: orca | file: apps/desktop/src-tauri/src/lib.rs | author: watchthelight </wtl>
//! The Orca desktop shell: two windows and the commands their pages may call.
//!
//! What the commands do is in `orca-app` (`crates/app`), which does not depend on Tauri: every
//! `#[tauri::command]` here is a thin wrapper over the method of [`App`] that has its name, and
//! every event the page hears is an [`orca_app::Event`] forwarded by [`forward`]. This crate is
//! what is left that needs a window: the two windows and their hooks, the tray icon
//! ([`tray`]), the compact player's place on the screen ([`compact`]), the single-instance
//! hand-over, the WebView's own settings and the browser's arguments.
//!
//! The small `splash` window is on screen first and shows how far startup has come. Once it has
//! drawn itself the `main` window is created hidden, and it is shown when every stage in
//! [`orca_app::startup`] has completed. Which window may call which command is set in
//! `capabilities/`, and `build.rs` makes that binding.
//!
//! A Pod belongs to the shell, not to the page ([`orca_app::pod`]). While the window is in one,
//! closing the window hides it and the Pod goes on. The tray icon brings the window back and
//! says how the Pod stands ([`tray`]), and quitting from there is asked about first. A page
//! hears nothing about its window going out of sight, so the shell tells it ([`page_seen`]).
//!
//! In a Pod the main window can be the compact player: the same window and page, made small
//! and kept above other windows when asked ([`compact`]).
//!
//! One copy of Orca runs at a time. A second start hands over what it was started with and
//! ends, and the first copy comes to the front. That is how an `orca://` link that was opened
//! in a browser or a chat reaches the window ([`App::second_start`]).

mod compact;
mod tray;

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use orca_app::startup::Stage;
use orca_app::{
    App, AppInfo, CloseAction, Config, Event, Host, StartupDriver, accounts, avatar, discord,
    friends, library, players, pod, update, webcontrol,
};
use tauri::ipc::Response;
use tauri::utils::config::WindowConfig;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindowBuilder, WindowEvent};

use compact::Compact;

const MAIN: &str = "main";
const SPLASH: &str = "splash";

/// What the shell gives `orca-app` that only Tauri has. The handle is set once the Tauri app is
/// built; until then there is no data folder to name.
#[derive(Debug, Default)]
struct TauriHost {
    handle: OnceLock<AppHandle>,
}

impl Host for TauriHost {
    fn data_dir(&self) -> Option<std::path::PathBuf> {
        self.handle.get()?.path().app_local_data_dir().ok()
    }

    fn resource_dir(&self) -> Option<std::path::PathBuf> {
        self.handle.get()?.path().resource_dir().ok()
    }

    fn webview_version(&self) -> Option<String> {
        tauri::webview_version().ok()
    }

    fn exit(&self, code: i32) {
        match self.handle.get() {
            Some(handle) => handle.exit(code),
            None => std::process::exit(code),
        }
    }

    fn before_exit(&self) {
        if let Some(handle) = self.handle.get() {
            handle.cleanup_before_exit();
        }
    }
}

/// A second start of Orca: a link was opened outside it, or it was started again while it sat
/// in the tray. That start ends without making a window, and what it was started with arrives
/// here as a window message.
fn second_start(app: &AppHandle, arguments: Vec<String>) {
    app.state::<App>().second_start(arguments);
    show_main(app);
}

/// Hands what `orca-app` raises to the page, and to the tray.
fn forward(app: &AppHandle, event: &Event) {
    match event {
        Event::Tray(lines) => tray::apply(app, lines.clone()),
        // Somebody chose something on the tray icon that the page answers: the window comes up
        // first, because a menu that has closed cannot say anything.
        Event::QuitAsked | Event::LeaveAsked | Event::PodRefused(_) => {
            let window = app.clone();
            if let Err(error) = app.run_on_main_thread(move || show_main(&window)) {
                log::warn!(target: "orca::shell", "could not show the window: {error}");
            }
            tell_page(app, event);
        }
        Event::CloseAsked => {
            // The window stays where it is. If the page cannot be told, it goes out of sight
            // instead, so a page that does not answer cannot keep the window open.
            if !tell_page(app, event) {
                page_seen(app, false);
                if let Some(main) = app.get_webview_window(MAIN) {
                    let _ = main.hide();
                }
            }
        }
        _ => {
            tell_page(app, event);
        }
    }
}

/// Emits `event` to the pages under its name. Whether it was sent.
fn tell_page(app: &AppHandle, event: &Event) -> bool {
    let (Some(name), Some(json)) = (event.name(), event.json()) else { return true };
    match app.emit_str(name, json) {
        Ok(()) => true,
        Err(error) => {
            log::warn!(target: "orca::shell", "could not send {name}: {error}");
            false
        }
    }
}

/// The loading window asks where startup stands, once, after it began to listen for changes.
#[tauri::command]
fn startup_state(app: State<'_, App>) -> orca_app::startup::Snapshot {
    app.startup_state()
}

/// The loading page has laid out its first state. WebView2 may withhold frame callbacks
/// while hidden, so the separate paint report comes only after this window is visible.
#[tauri::command]
fn splash_ready(app: AppHandle) -> Result<(), String> {
    if !app.state::<App>().is_revealed()
        && let Some(splash) = app.get_webview_window(SPLASH)
    {
        splash.show().map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// The loading window has drawn a frame with that state on it. The main window is not created
/// before this, so the stages that follow are seen as they complete.
#[tauri::command]
fn splash_painted(app: State<'_, App>) {
    app.splash_painted();
}

/// The interface built its screen. This is the last startup stage.
#[tauri::command]
fn interface_ready(app: State<'_, App>) {
    app.interface_ready();
}

/// The button the loading window offers when startup stalls or fails. [`run`] turns a failed
/// start into a failure code, whatever is asked for here.
#[tauri::command]
fn quit_app(app: State<'_, App>) {
    app.quit_app();
}

#[tauri::command]
fn app_info(app: State<'_, App>) -> AppInfo {
    app.app_info()
}

/// Which players are open, for the music player choice. Reading the two lists blocks for a few
/// milliseconds, so this runs off the main thread.
#[tauri::command]
async fn player_status(app: State<'_, App>) -> Result<Vec<players::PlayerStatus>, String> {
    app.player_status().await
}

/// The "Open Spotify" and "Open TIDAL" buttons.
#[tauri::command]
async fn open_player(app: State<'_, App>, player: players::Player) -> Result<(), String> {
    app.open_player(player).await
}

/// The "Restart Spotify" and "Restart TIDAL" buttons: close the player and start it with its
/// debugging port, so that Orca can load exact tracks through the player's page.
#[tauri::command]
async fn restart_player(app: State<'_, App>, player: players::Player) -> Result<(), String> {
    app.restart_player(player).await
}

#[tauri::command]
async fn pod_create(
    app: State<'_, App>,
    player: players::Player,
    name: String,
    hue: u16,
) -> Result<(), pod::StartFailure> {
    app.pod_create(player, name, hue).await
}

#[tauri::command]
async fn pod_join(
    app: State<'_, App>,
    player: players::Player,
    name: String,
    hue: u16,
    invitation: String,
) -> Result<(), pod::StartFailure> {
    app.pod_join(player, name, hue, invitation).await
}

/// Everything the page asks of its Pod goes through here. The engine answers each request,
/// and a refusal comes back with its reason.
#[tauri::command]
async fn pod_command(
    app: State<'_, App>,
    command: orca_engine::Command,
) -> Result<(), orca_engine::Refusal> {
    app.pod_command(command).await
}

/// The Pod as it stands, for a page that has just loaded. Changes arrive as events after that.
#[tauri::command]
async fn pod_view(app: State<'_, App>) -> Result<Option<orca_engine::PodView>, ()> {
    Ok(app.pod_view().await)
}

#[tauri::command]
async fn pod_telemetry(app: State<'_, App>) -> Result<Option<orca_engine::Telemetry>, ()> {
    Ok(app.pod_telemetry().await)
}

#[tauri::command]
async fn pod_reach(app: State<'_, App>) -> Result<Option<pod::Reach>, ()> {
    Ok(app.pod_reach().await)
}

/// Removes what Orca keeps about which track on one service is which on the other, and says
/// how many files that was. Refused during a Pod, whose resolver holds the matches in memory
/// and would write them out again.
#[tauri::command]
fn clear_matches(app: State<'_, App>) -> Result<u32, String> {
    app.clear_matches()
}

#[tauri::command]
fn installation_state(app: State<'_, App>) -> Result<Option<orca_app::InstallationState>, String> {
    app.installation_state()
}

#[tauri::command]
fn install_orca(app: State<'_, App>) -> Result<(), String> {
    app.install_orca()
}

#[tauri::command]
fn uninstall_orca(app: State<'_, App>) -> Result<(), String> {
    app.uninstall_orca()
}

/// Read or change only the installed copy's desktop shortcut.
#[tauri::command]
fn desktop_shortcut(app: State<'_, App>, enabled: Option<bool>) -> Result<Option<bool>, String> {
    app.desktop_shortcut(enabled)
}

/// "Check for updates": asks the release page whether a newer version is published.
#[tauri::command]
async fn update_check(
    app: State<'_, App>,
    installed: Option<bool>,
) -> Result<update::UpdateState, String> {
    app.update_check(installed.unwrap_or(false)).await
}

/// Installs the version the last check found and starts Orca again. During a Pod it is refused
/// with `in_pod` until the person has said yes to ending the Pod (`end_pod`), which the page asks:
/// "Updating will end the current Pod. Are you sure?"
#[tauri::command]
async fn update_install(
    app: State<'_, App>,
    end_pod: Option<bool>,
    installed: Option<bool>,
) -> Result<(), String> {
    app.update_install(end_pod, installed.unwrap_or(false)).await
}

/// Whether friends are on, what is shown, and the Orca id.
#[tauri::command]
fn friends_state(app: State<'_, App>) -> friends::FriendsState {
    app.friends_state()
}

/// Turns friends, online status and the Pod listing on or off, with the name and color to show.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn friends_set(
    app: State<'_, App>,
    on: bool,
    show_online: bool,
    list_pod: bool,
    share_stats: Option<bool>,
    name: String,
    hue: u16,
) -> Result<friends::FriendsState, String> {
    app.friends_set(on, show_online, list_pod, share_stats, name, hue).await
}

/// One friend's page: time together as the service keeps it and as this computer counted it.
#[tauri::command]
async fn friends_stats(app: State<'_, App>, id: String) -> Result<friends::FriendStats, String> {
    app.friends_stats(id).await
}

/// The Friends tab's header: this month's Pod time and the friend of the month.
#[tauri::command]
async fn friends_summary(app: State<'_, App>) -> Result<friends::FriendsSummary, String> {
    app.friends_summary().await
}

/// Deletes the Orca id and everything the service and this computer hold about it.
#[tauri::command]
async fn friends_forget(app: State<'_, App>) -> Result<(), String> {
    app.friends_forget().await
}

/// Friends, with the time spent together, and requests both ways.
#[tauri::command]
async fn friends_list(app: State<'_, App>) -> Result<friends::FriendsPage, String> {
    app.friends_list().await
}

/// A new friend code, good for a day.
#[tauri::command]
async fn friends_code(app: State<'_, App>) -> Result<orca_friends::FriendCode, String> {
    app.friends_code().await
}

/// Asks to be friends, by a code someone gave or by the id of someone in the Pod.
#[tauri::command]
async fn friends_ask(
    app: State<'_, App>,
    code: Option<String>,
    id: Option<String>,
) -> Result<orca_friends::Asked, String> {
    app.friends_ask(code, id).await
}

/// Accepts or declines a friend request.
#[tauri::command]
async fn friends_answer(app: State<'_, App>, id: String, accept: bool) -> Result<(), String> {
    app.friends_answer(id, accept).await
}

/// Ends a friendship, or takes back a request.
#[tauri::command]
async fn friends_remove(app: State<'_, App>, id: String) -> Result<(), String> {
    app.friends_remove(id).await
}

/// A friend's picture, or a listed host's. An empty answer means there is none.
#[tauri::command]
async fn friends_picture(app: State<'_, App>, id: String) -> Result<Response, String> {
    app.friends_picture(id).await.map(Response::new)
}

/// The Pods their hosts listed under Join a Pod.
#[tauri::command]
async fn listed_pods(app: State<'_, App>) -> Result<Vec<orca_friends::ListedPod>, String> {
    app.listed_pods().await
}

/// The invitation of a listed Pod. Joining with it asks the host.
#[tauri::command]
async fn listed_ask(app: State<'_, App>, host: String) -> Result<String, String> {
    app.listed_ask(host).await
}

/// The license texts, for the settings to show. `missing` when this copy came without the
/// file, as the program without an installer does.
#[tauri::command]
fn license_notices(app: State<'_, App>) -> Result<String, String> {
    app.license_notices()
}

/// Whether a service's library can be shown, and whether a new sign-in is needed first.
#[tauri::command]
async fn library_state(
    app: State<'_, App>,
    player: players::Player,
) -> Result<library::LibraryState, ()> {
    Ok(app.library_state(player).await)
}

/// The listener's playlists at a service, a page at a time.
#[tauri::command]
async fn library_playlists(
    app: State<'_, App>,
    player: players::Player,
    from: Option<String>,
) -> Result<library::ShelfPage, library::LibraryFailure> {
    app.library_playlists(player, from).await
}

/// The albums the listener saved at a service, a page at a time.
#[tauri::command]
async fn library_albums(
    app: State<'_, App>,
    player: players::Player,
    from: Option<String>,
) -> Result<library::ShelfPage, library::LibraryFailure> {
    app.library_albums(player, from).await
}

/// The tracks of a playlist, an album or the liked songs, a page at a time.
#[tauri::command]
async fn library_tracks(
    app: State<'_, App>,
    player: players::Player,
    kind: orca_catalog::ShelfKind,
    id: String,
    from: Option<String>,
) -> Result<library::TrackPage, library::LibraryFailure> {
    app.library_tracks(player, kind, id, from).await
}

/// Tracks, albums and artists for a search text, on the listener's own sign-in.
#[tauri::command]
async fn library_find(
    app: State<'_, App>,
    player: players::Player,
    query: String,
) -> Result<library::Found, library::LibraryFailure> {
    app.library_find(player, query).await
}

/// An artist's page.
#[tauri::command]
async fn library_artist(
    app: State<'_, App>,
    player: players::Player,
    id: String,
) -> Result<library::Artist, library::LibraryFailure> {
    app.library_artist(player, id).await
}

/// Which of these tracks the listener liked.
#[tauri::command]
async fn library_liked(
    app: State<'_, App>,
    player: players::Player,
    ids: Vec<String>,
) -> Result<Vec<bool>, library::LibraryFailure> {
    app.library_liked(player, ids).await
}

/// Likes a track, or takes the like back. Only on the listener's press.
#[tauri::command]
async fn library_like(
    app: State<'_, App>,
    player: players::Player,
    id: String,
    on: bool,
) -> Result<(), library::LibraryFailure> {
    app.library_like(player, id, on).await
}

/// Adds tracks to one of the listener's playlists. Only on the listener's press.
#[tauri::command]
async fn library_add(
    app: State<'_, App>,
    player: players::Player,
    playlist: String,
    ids: Vec<String>,
) -> Result<(), library::LibraryFailure> {
    app.library_add(player, playlist, ids).await
}

/// How the sign-in to each music service stands. Spotify and YouTube Music have none in Orca:
/// each counts as signed in while its window runs with the port Orca opens (decision 0015,
/// decision 0020).
#[tauri::command]
async fn accounts(app: State<'_, App>) -> Result<Vec<accounts::Account>, ()> {
    Ok(app.accounts().await)
}

/// Opens a service's sign-in page in the browser and waits for it, three minutes at most.
#[tauri::command]
async fn account_sign_in(
    app: State<'_, App>,
    player: players::Player,
) -> Result<(), accounts::SignInFailure> {
    app.account_sign_in(player).await
}

/// How the Discord sign-in (for the Discord picture) stands.
#[tauri::command]
fn discord_account(app: State<'_, App>) -> accounts::DiscordAccount {
    app.discord_account()
}

/// Opens Discord's sign-in page in the browser, asking for `identify` only, and waits for it.
#[tauri::command]
async fn discord_sign_in(app: State<'_, App>) -> Result<(), accounts::SignInFailure> {
    app.discord_sign_in().await
}

/// Forgets the Discord sign-in. The kept picture stays.
#[tauri::command]
async fn discord_sign_out(app: State<'_, App>) -> Result<(), String> {
    app.discord_sign_out().await
}

/// The listener's Discord picture as Discord has it now, as the original file. Fails as
/// `account_picture` does.
#[tauri::command]
async fn discord_picture(app: State<'_, App>) -> Result<Response, String> {
    app.discord_picture().await.map(Response::new)
}

/// Ends the wait of a sign-in that was started.
#[tauri::command]
fn account_cancel(app: State<'_, App>) {
    app.account_cancel();
}

/// Forgets the listener at a service.
#[tauri::command]
async fn account_sign_out(app: State<'_, App>, player: players::Player) -> Result<(), String> {
    app.account_sign_out(player).await
}

/// The profile picture of the listener's account at a service, as the original file. Fails with
/// `not_signed_in`, `sign_in_again` (the kept TIDAL sign-in lacks the scope for it),
/// `no_picture` or `network: <why>`.
#[tauri::command]
async fn account_picture(app: State<'_, App>, player: players::Player) -> Result<Response, String> {
    app.account_picture(player).await.map(Response::new)
}

/// Keeps the picture the person chose, already shrunk by the page to a small WebP. The bytes are
/// the raw request body and the service it came from (`spotify` or `tidal`) is the `source`
/// header.
#[tauri::command]
fn avatar_save(app: State<'_, App>, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("the picture must be sent as bytes".to_owned());
    };
    let source =
        request.headers().get("source").and_then(|value| value.to_str().ok()).unwrap_or("");
    app.avatar_save(source, bytes)
}

/// The kept picture and the service it came from, or nothing.
#[tauri::command]
fn avatar_get(app: State<'_, App>) -> Option<avatar::Saved> {
    app.avatar_get()
}

/// Removes the kept picture.
#[tauri::command]
fn avatar_clear(app: State<'_, App>) -> Result<(), String> {
    app.avatar_clear()
}

/// A line from the page for Orca's log: an error the page caught, mostly. Cut to 2000
/// characters; the log scrubs it like every other line.
#[tauri::command]
fn log_page(app: State<'_, App>, level: String, message: String) {
    app.log_page(&level, &message);
}

/// What "Send logs" would send, for the window to show first.
#[tauri::command]
fn logs_preview(app: State<'_, App>) -> orca_app::diag::LogsPreview {
    app.logs_preview()
}

/// Sends the log with what the listener typed. Gives back the service's reference.
#[tauri::command]
async fn logs_send(app: State<'_, App>, note: String, reply_to: String) -> Result<String, String> {
    app.logs_send(note, reply_to).await
}

/// The oldest note about an earlier run that ended badly, if there is one.
#[tauri::command]
fn crash_pending(app: State<'_, App>) -> Option<orca_diag::crash::Note> {
    app.crash_pending()
}

/// Sends a crash note with what the listener typed, then removes it.
#[tauri::command]
async fn crash_send(
    app: State<'_, App>,
    id: String,
    note: String,
    reply_to: String,
    with_log: bool,
) -> Result<String, String> {
    app.crash_send(id, note, reply_to, with_log).await
}

/// Throws a crash note away unsent.
#[tauri::command]
fn crash_forget(app: State<'_, App>, id: String) {
    app.crash_forget(&id);
}

/// Whether the usage counts are on, and what the next report would hold.
#[tauri::command]
fn usage_state(app: State<'_, App>) -> orca_app::diag::UsageState {
    app.usage_state()
}

/// Switches the usage counts on or off.
#[tauri::command]
fn usage_set(app: State<'_, App>, on: bool) {
    app.usage_set(on);
}

/// The app's look, for the phone of Web Control to wear (webcontrol.rs, `theme_of`).
#[tauri::command]
fn web_control_theme(app: State<'_, App>, theme: serde_json::Value) {
    app.web_control_theme(&theme);
}

/// Orca in Discord's activity status (discord.rs): what the page wants shown.
#[tauri::command]
fn discord_set(app: State<'_, App>, on: bool, pod: Option<(u8, u8)>) {
    app.discord_set(on, pod);
}

/// Whether this copy can show Orca in Discord, and whether Discord has it now.
#[tauri::command]
fn discord_state(app: State<'_, App>) -> discord::DiscordState {
    app.discord_state()
}

/// The few addresses outside Orca the page may open, by name: the artist of the picture in the
/// intro, and a new email to Orca's support. Anything else is refused, so a page can never open
/// an address of its own choosing.
#[tauri::command(async)]
fn open_page(app: State<'_, App>, page: String) -> Result<(), String> {
    app.open_page(&page)
}

/// The short form of the Pod's invitation link, for `Copy link`. Leaves the sealed invitation
/// with the report service (short_link.rs). The page falls back to the long link on an error.
#[tauri::command]
async fn link_shorten(app: State<'_, App>, link: String) -> Result<String, String> {
    app.link_shorten(&link).await
}

#[tauri::command]
fn sync_presets(app: State<'_, App>) -> pod::Presets {
    app.sync_presets()
}

/// Leaves or ends the Pod and forgets it, so the window is free for another.
#[tauri::command]
async fn pod_close(app: State<'_, App>) -> Result<(), ()> {
    app.pod_close().await;
    Ok(())
}

/// Turns Web Control on: starts the local server and returns the address and token for the QR
/// code (docs/decisions/0016-web-control-from-a-phone.md).
#[tauri::command]
async fn webcontrol_start(
    app: State<'_, App>,
    mode: webcontrol::Mode,
) -> Result<webcontrol::Opened, String> {
    app.webcontrol_start(mode).await
}

/// Turns Web Control off.
#[tauri::command]
async fn webcontrol_stop(app: State<'_, App>) -> Result<(), ()> {
    app.webcontrol_stop().await;
    Ok(())
}

/// What Web Control is serving now, if it is on.
#[tauri::command]
async fn webcontrol_opened(app: State<'_, App>) -> Result<Option<webcontrol::Opened>, ()> {
    Ok(app.webcontrol_opened().await)
}

/// The computer's own latitude and longitude from the Windows location service, for the live sky
/// (docs/design/live-sky.md). It is read here and handed to the interface, which keeps it on this
/// computer and never sends it. Fails with a reason the interface shows when location is off or
/// not allowed for apps, so the listener can set a place by hand instead.
#[tauri::command]
async fn sky_locate(app: State<'_, App>) -> Result<[f64; 2], String> {
    app.sky_locate().await
}

#[tauri::command]
async fn track_search(
    app: State<'_, App>,
    query: String,
) -> Result<Vec<pod::Hit>, pod::FindFailure> {
    app.track_search(&query).await
}

#[tauri::command]
async fn track_link(app: State<'_, App>, text: String) -> Result<pod::Linked, pod::FindFailure> {
    app.track_link(&text).await
}

/// The bytes of a cover from a music service's image host.
#[tauri::command]
async fn cover(app: State<'_, App>, address: String) -> Result<Response, String> {
    app.cover(&address).await.map(Response::new)
}

/// The bytes of the night sky's finer map for a window that needs `level` (skymap.rs), once the
/// work started at launch has the maps on disk. Empty when no finer map is needed or held.
#[tauri::command]
async fn sky_map(app: State<'_, App>, level: u32) -> Result<Response, String> {
    app.sky_map(level).await.map(Response::new)
}

/// The bytes of the cover the player shows with `title`. An empty answer means there is none.
#[tauri::command(async)]
fn player_cover(
    app: State<'_, App>,
    player: players::Player,
    title: String,
) -> Result<Response, String> {
    app.player_cover(player, &title).map(Response::new)
}

/// The page's answer to the `quit-asked` event: leave or end the Pod, then quit.
#[tauri::command]
async fn quit_orca(app: State<'_, App>) -> Result<(), ()> {
    app.quit_orca().await;
    Ok(())
}

/// The invitation link that was opened outside Orca, handed out once. The page asks when it
/// starts and whenever `invitation-opened` reaches it.
#[tauri::command]
fn take_invitation(app: State<'_, App>) -> Option<String> {
    app.take_invitation()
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
        app.state::<App>().compact_player_used();
    }
    let glide = glide.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Compact>().set(&window, on, on_top, glide).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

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
    let revealed = app.state::<App>().is_revealed();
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

/// What the startup supervisor asks of the windows.
struct Driver(AppHandle);

impl StartupDriver for Driver {
    /// Create the main window as `tauri.conf.json` describes it. It starts hidden and begins to
    /// load the interface at once.
    fn open_main(&self) -> Result<(), String> {
        let app = &self.0;
        if orca_app::dev_fault("ORCA_DEV_FAIL_MAIN") {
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

    fn show_main(&self) -> Result<(), String> {
        let main = self.0.get_webview_window(MAIN).ok_or("window not found")?;
        main.show().map_err(|error| error.to_string())?;
        // Focus is a courtesy. A refusal by the window manager is not a startup failure.
        let _ = main.set_focus();
        Ok(())
    }

    fn close_splash(&self) {
        if let Some(splash) = self.0.get_webview_window(SPLASH) {
            // A loading window that will not close stays where the person can close it by hand.
            let _ = splash.close();
        }
    }
}

/// Build the shell and run it until the last window closes. `launched` is the first thing
/// `main` reads, so the startup times count from there.
pub fn run(launched: Instant) -> ExitCode {
    // The log and the crash notes first, so that whatever happens next is written down.
    orca_app::diag::start();
    orca_app::wait_for_replaced_copy();
    // What an update left beside the program, now that the old program no longer runs.
    orca_app::update::clear_leftover();
    let host = Arc::new(TauriHost::default());
    let core = App::new(
        Arc::clone(&host) as Arc<dyn Host>,
        tauri::async_runtime::handle().inner().clone(),
        Config::from_env(launched),
    );
    let mut context = tauri::generate_context!();
    browser_arguments(context.config_mut());
    // An argument that is not valid Unicode is no link, and `std::env::args` would end the
    // program over one.
    core.keep_opened_link(
        std::env::args_os().skip(1).filter_map(|argument| argument.into_string().ok()),
    );
    let mut builder = tauri::Builder::default();
    if !orca_app::dev_many() {
        // First among the plugins: a second start ends inside this one. Tauri sets its plugins
        // up before it makes any window, so that start shows nothing and opens no browser.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, arguments, _folder| {
            second_start(app, arguments);
        }));
    }
    let built = builder
        .manage(core.clone())
        .manage(Seen::default())
        .manage(Compact::default())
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
            installation_state,
            install_orca,
            uninstall_orca,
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
                (MAIN, PageLoadEvent::Started) => app.state::<App>().advance(Stage::Request),
                (MAIN, PageLoadEvent::Finished) => app.state::<App>().advance(Stage::Page),
                _ => {}
            }
        })
        .on_window_event(|window, event| match (window.label(), event) {
            (SPLASH, WindowEvent::Destroyed) => {
                window.app_handle().state::<App>().splash_closed();
            }
            // Closing the window does not end a Pod. The window goes out of sight and the
            // tray icon brings it back. The first close of a run goes to the page, which
            // says so once to somebody who has not read it yet and then closes again.
            (MAIN, WindowEvent::CloseRequested { api, .. }) => {
                let app = window.app_handle();
                match app.state::<App>().close_requested() {
                    CloseAction::Close => {}
                    CloseAction::Ask => api.prevent_close(),
                    CloseAction::Hide => {
                        api.prevent_close();
                        page_seen(app, false);
                        let _ = window.hide();
                    }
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
        .setup(move |app| {
            // The shell can name its data folder from here on.
            let _ = host.handle.set(app.handle().clone());
            let core = app.state::<App>().inner().clone();
            let handle = app.handle().clone();
            core.on_event(move |event| forward(&handle, event));
            // Only a first start gets here: a second one ended in the plugin above.
            orca_app::scheme::register();
            if let Err(error) = tray::build(app) {
                // Without the icon a hidden window could not be reached again, and the close
                // handler above would strand a Pod. Better not to start.
                return Err(format!("the tray icon could not be made: {error}").into());
            }
            core.start_services();
            let supervised = core.clone();
            let driver = Driver(app.handle().clone());
            std::thread::Builder::new()
                .name("orca-startup".into())
                .spawn(move || supervised.supervise(&driver))?;
            let monitors: Vec<(u32, u32)> = app
                .handle()
                .available_monitors()
                .unwrap_or_default()
                .iter()
                .map(|monitor| (monitor.size().width, monitor.size().height))
                .collect();
            core.start_background_work(&monitors)?;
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
    if code != 0 || core.has_failed() { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

#[cfg(test)]
mod tests {
    use super::own_page;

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
