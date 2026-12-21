// <wtl> project: orca | file: crates/app/src/app.rs | author: watchthelight </wtl>
//! [`App`]: the shell's state and the commands of the interface as methods.
//!
//! One [`App`] is built at startup, before any window, and is cheap to clone. It holds the
//! Pod, the friends, the sign-ins, Web Control, the update state and the startup tracker, which
//! the Tauri shell used to keep as separate managed states.
//!
//! What only a window system can give is behind [`Host`]. What the page used to hear as events
//! comes out of [`App::on_event`] and [`App::subscribe`] ([`crate::Event`]).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use orca_engine::{Command, PodView, Refusal, Telemetry};
use serde::Serialize;
use tokio::runtime::Handle;
use tokio::sync::broadcast;

use crate::accounts::{self, Accounts};
use crate::discord::{self, Discord};
use crate::event::Bus;
use crate::friends::{self, Friends};
use crate::liminal::Liminal;
use crate::lyrics::{self, Lyrics};
use crate::pod::{self, Pods};
use crate::skymap::{self, SkyMaps};
use crate::startup::{FailedStep, Next, Snapshot, Stage, Tracker};
use crate::tray::Lines;
use crate::update::{self, Updates};
use crate::webcontrol::{self, WebControl};
use crate::{Event, avatar, cover, diag, library, players, short_link};

/// What only a window system can give the shell.
///
/// The Tauri shell implements it over its app handle. A native front end implements it over
/// its own folders and its event loop. Every method may be called from any thread.
pub trait Host: std::fmt::Debug + Send + Sync + 'static {
    /// The folder for what Orca keeps on this computer (Tauri's `app_local_data_dir`). `None`
    /// when it is not known.
    fn data_dir(&self) -> Option<PathBuf>;

    /// The folder the program's resources are in (Tauri's `resource_dir`), if it has one.
    fn resource_dir(&self) -> Option<PathBuf>;

    /// The version of the WebView runtime drawing the windows, when there is one and it could
    /// be read. A front end without a WebView has none.
    fn webview_version(&self) -> Option<String> {
        None
    }

    /// Ends the program with `code`, closing what has to be closed.
    fn exit(&self, code: i32);

    /// Called just before the program ends itself to start its new version.
    fn before_exit(&self) {}
}

/// How Orca is configured at start. The switches that only debug builds read (`ORCA_DEV_PLAYER`,
/// `ORCA_DEV_ACCOUNTS`, `ORCA_DEV_DATA_DIR`, `ORCA_DEV_SKY_DIR`, `ORCA_DEV_MANY` and the like)
/// are read where they are used, as they always were. [`Config::from_env`] reads the one
/// decision that is taken once.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// When the program started: every startup time counts from here.
    pub launched: Instant,
    /// Whether this run leaves the kept sign-ins alone ([`pod::dev_quiet_accounts`]).
    pub quiet_accounts: bool,
}

impl Config {
    /// The configuration the environment asks for.
    pub fn from_env(launched: Instant) -> Self {
        Self { launched, quiet_accounts: pod::dev_quiet_accounts() }
    }
}

/// A missing version means this account has no registered installation.
#[derive(Debug, Serialize)]
pub struct InstallationState {
    pub version: Option<String>,
}

/// What the interface shows about this build. Every value is read at run time.
#[derive(Debug, Serialize)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub debug_build: bool,
    pub protocol: String,
    pub protocol_minor: u16,
    /// Version of the WebView2 runtime drawing the windows, if it could be read.
    pub webview: Option<String>,
    pub startup: Snapshot,
}

/// What a window does when it is asked to close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    /// The window is in no Pod: let it close.
    Close,
    /// The window is in a Pod and this is the first close of the run. It stays where it is and
    /// the page was told ([`Event::CloseAsked`]), so it can say once that Orca goes on in the
    /// tray. If the front end cannot tell the page, it hides the window as for [`Self::Hide`].
    Ask,
    /// The window is in a Pod: hide it, and the tray icon brings it back.
    Hide,
}

/// What the startup supervisor asks of the windows. All three run on the supervisor's thread.
pub trait StartupDriver {
    /// Creates the main window, hidden, and begins loading the interface.
    fn open_main(&self) -> Result<(), String>;
    /// Shows the main window. Failing to is a startup failure.
    fn show_main(&self) -> Result<(), String>;
    /// Closes the loading window, once the main one is shown.
    fn close_splash(&self);
}

struct Parts {
    host: Arc<dyn Host>,
    runtime: Handle,
    bus: Bus,
    config: Config,
    pods: Pods,
    friends: Friends,
    accounts: Accounts,
    discord: Discord,
    liminal: Liminal,
    updates: Updates,
    webcontrol: WebControl,
    shortened: short_link::Shortened,
    skymaps: SkyMaps,
    lyrics: Lyrics,
    opened_link: Mutex<Option<String>>,
    tracker: Mutex<Tracker>,
    changed: Condvar,
    close_asked: AtomicBool,
}

/// The shell without a window. See the module.
#[derive(Clone)]
pub struct App(Arc<Parts>);

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App").field("launched", &self.0.config.launched).finish_non_exhaustive()
    }
}

/// The argument that tells a new copy of Orca which copy it replaces after an update.
pub const AFTER_UPDATE: &str = "--after-update=";

/// When started by an update, waits for the copy it replaces to end, for ten seconds at most.
pub fn wait_for_replaced_copy() {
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

/// The few addresses outside Orca the page may open, by name: the artist of the picture in the
/// intro, and a new email to Orca's support. Anything else is refused, so a page can never open
/// an address of its own choosing.
const PAGES: &[(&str, &str)] = &[
    ("artist", "https://sobakazmiy.bsky.social"),
    ("support", "mailto:orca@watchthelight.org"),
    ("sponsor", "https://github.com/sponsors/watchthelight"),
];

impl App {
    /// Builds the shell's state. No window is made, nothing is started: see
    /// [`Self::start_services`] and [`Self::start_background_work`]. `runtime` is the one the
    /// shell's tasks run on.
    pub fn new(host: Arc<dyn Host>, runtime: Handle, config: Config) -> Self {
        let bus = Bus::new();
        // The lyrics tell the bus when they change, and look at every view of the Pod. They
        // are off until the listener turns them on, and off they send nothing.
        let told = bus.clone();
        let lyrics = Lyrics::new(Arc::new(lyrics::Http::default()), move |update| {
            told.emit(Event::Lyrics(Box::new(update)));
        });
        let watching = (lyrics.clone(), runtime.clone());
        bus.on_event(move |event| {
            if let Event::PodView(view) = event {
                watching.0.on_view(view, &watching.1);
            }
        });
        Self(Arc::new(Parts {
            host,
            runtime,
            bus: bus.clone(),
            lyrics,
            config,
            pods: Pods::default(),
            friends: Friends::default(),
            accounts: Accounts::open(config.quiet_accounts),
            discord: Discord::default(),
            liminal: Liminal::new(move || bus.emit(Event::Liminal)),
            updates: Updates::default(),
            webcontrol: WebControl::new(),
            shortened: short_link::Shortened::default(),
            skymaps: SkyMaps::default(),
            opened_link: Mutex::new(None),
            tracker: Mutex::new(Tracker::new()),
            changed: Condvar::new(),
            close_asked: AtomicBool::new(false),
        }))
    }

    // The parts, for the modules that work together.

    pub(crate) fn host(&self) -> &Arc<dyn Host> {
        &self.0.host
    }

    pub(crate) fn pods(&self) -> &Pods {
        &self.0.pods
    }

    pub(crate) fn friends(&self) -> &Friends {
        &self.0.friends
    }

    /// The kept sign-ins. (The command [`Self::accounts`] lists how they stand.)
    pub(crate) fn sign_ins(&self) -> &Accounts {
        &self.0.accounts
    }

    pub(crate) fn webcontrol(&self) -> &WebControl {
        &self.0.webcontrol
    }

    pub(crate) fn skymaps(&self) -> &SkyMaps {
        &self.0.skymaps
    }

    /// Runs `future` on the shell's runtime, from any thread.
    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.0.runtime.spawn(future)
    }

    /// The runtime the shell's tasks run on.
    pub fn runtime(&self) -> &Handle {
        &self.0.runtime
    }

    /// When the program started.
    pub fn launched(&self) -> Instant {
        self.0.config.launched
    }

    // Events.

    /// Registers a callback for every [`Event`] from now on. It runs in place on the thread
    /// that raised the event, in order, and misses none, so keep it short: post to the front
    /// end's own thread and return. It must not call [`Self::tray_lines`].
    pub fn on_event(&self, sink: impl Fn(&Event) + Send + Sync + 'static) {
        self.0.bus.on_event(sink);
    }

    /// A channel of the [`Event`]s from now on, for a front end that polls or awaits.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.0.bus.subscribe()
    }

    pub(crate) fn bus(&self) -> &Bus {
        &self.0.bus
    }

    /// The Pod lines the tray menu shows now, if it is the menu of a Pod.
    pub fn tray_lines(&self) -> Option<Lines> {
        self.0.bus.tray_lines()
    }

    // Startup.

    /// Starts what runs for as long as the program does: friends and the Discord status. Called
    /// from setup, once, on the first start.
    pub fn start_services(&self) {
        self.0.friends.open(self);
        // Reads the lyrics switch from the data folder. Nothing is asked of anyone for it.
        if let Some(folder) = pod::cache_folder(self) {
            self.0.lyrics.open(folder);
        }
        self.spawn(friends::run(self.clone()));
        self.0.discord.start(&self.0.runtime);
        self.start_liminal();
    }

    /// Starts the work that is not a window's: taking off the mute an earlier run left, the
    /// night sky's finer maps, the usage report. `monitors` are the sizes in pixels of the
    /// displays, for the finer map's level (an empty list asks for the one that ships). Marks
    /// the shell stage done at the end.
    ///
    /// Before any window is shown, so the finer sky map is on disk before the sky can be
    /// turned to night (skymap.rs). A first start waits for it in the loading window.
    pub fn start_background_work(&self, monitors: &[(u32, u32)]) -> std::io::Result<()> {
        let app = self.clone();
        std::thread::Builder::new()
            .name("orca-leftover-mute".into())
            .spawn(move || app.undo_leftover_mutes())?;
        let sky = self.clone();
        skymap::start(self, monitors, move || sky.advance(Stage::Sky));
        self.advance(Stage::Shell);
        diag::send_usage_later(self);
        diag::dev_crash();
        Ok(())
    }

    /// A run of Orca that was ended while a track loaded left the player muted in the Windows
    /// volume mixer. This start takes that off. Off the main thread, because it talks to the
    /// audio session API.
    fn undo_leftover_mutes(&self) {
        let Some(folder) = pod::cache_folder(self) else { return };
        for player in orca_players::undo_leftover_mutes(&folder) {
            log::info!(target: "orca::shell", "took off the mute an earlier run left on {player:?}");
        }
    }

    /// The tracker holds plain values, so it is still good after a panic elsewhere.
    fn tracker(&self) -> MutexGuard<'_, Tracker> {
        self.0.tracker.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Apply one change and wake the supervisor. Returns the new snapshot when there is news
    /// for the pages.
    fn update_tracker(&self, change: impl FnOnce(&mut Tracker, Duration)) -> Option<Snapshot> {
        let mut tracker = self.tracker();
        let before = tracker.revision();
        change(&mut tracker, self.0.config.launched.elapsed());
        let news = (tracker.revision() != before).then(|| tracker.snapshot());
        drop(tracker);
        self.0.changed.notify_all();
        news
    }

    fn announce(&self, news: Option<Snapshot>) {
        if let Some(snapshot) = news {
            self.0.bus.emit(Event::StartupProgress(Box::new(snapshot)));
        }
    }

    /// A startup stage completed.
    pub fn advance(&self, stage: Stage) {
        let news = self.update_tracker(|tracker, now| {
            tracker.complete(stage, now);
        });
        self.announce(news);
    }

    /// Startup cannot go on. The tracker decides whether a loading window can say so.
    pub fn fail(&self, step: FailedStep, detail: String) {
        log::warn!(target: "orca::shell", "could not start: {} ({detail})", step.id());
        let news = self.update_tracker(|tracker, _| {
            tracker.fail(step, detail);
        });
        self.announce(news);
    }

    /// The loading window is gone.
    pub fn splash_closed(&self) {
        self.update_tracker(|tracker, _| tracker.splash_closed());
    }

    /// Whether startup has revealed the main window.
    pub fn is_revealed(&self) -> bool {
        self.tracker().is_revealed()
    }

    /// Whether startup failed. The shell turns a failed start into a failure code.
    pub fn has_failed(&self) -> bool {
        self.tracker().has_failed()
    }

    /// Runs from setup until the main window is up, on its own thread. All decisions are the
    /// tracker's. This loop only waits, passes news on and carries out what the tracker asks
    /// for, through `driver`.
    pub fn supervise(&self, driver: &dyn StartupDriver) {
        let mut tracker = self.tracker();
        loop {
            let now = self.0.config.launched.elapsed();
            let before = tracker.revision();
            let next = tracker.tick(now);
            let news = (tracker.revision() != before).then(|| tracker.snapshot());
            // The lock is held from the decision into the wait, so no change can slip in
            // between the two. It is given up before anything that touches a window: those
            // calls run on the main thread, which takes this lock in its own hooks and commands.
            if let (Next::Wait { until }, None) = (next, &news) {
                tracker = match until {
                    Some(until) => {
                        let wait = until.saturating_sub(now);
                        self.0
                            .changed
                            .wait_timeout(tracker, wait)
                            .unwrap_or_else(PoisonError::into_inner)
                            .0
                    }
                    None => self.0.changed.wait(tracker).unwrap_or_else(PoisonError::into_inner),
                };
                continue;
            }
            drop(tracker);
            self.announce(news);
            match next {
                Next::Wait { .. } => {}
                Next::OpenMain => {
                    if let Err(detail) = driver.open_main() {
                        self.fail(FailedStep::OpenMain, detail);
                    }
                }
                Next::Reveal => self.reveal(driver),
                Next::Quit { failed } => {
                    self.0.host.exit(i32::from(failed));
                    return;
                }
                Next::Done => return,
            }
            tracker = self.tracker();
        }
    }

    /// Show the main window, then close the loading window. If the main window cannot be shown
    /// the loading window stays, so that it can say so.
    fn reveal(&self, driver: &dyn StartupDriver) {
        if let Err(detail) = driver.show_main() {
            self.fail(FailedStep::ShowMain, detail);
            return;
        }
        let news = self.update_tracker(|tracker, now| {
            tracker.revealed(now);
        });
        driver.close_splash();
        if let Some(snapshot) = &news
            && let Ok(line) = serde_json::to_string(snapshot)
        {
            // One line per start for whoever is measuring. It holds stage times only.
            log::info!(target: "orca::shell", "startup {line}");
        }
        self.announce(news);
    }

    // Links, quitting and closing: decisions the windows only carry out.

    /// Keeps the invitation link among `arguments` (the program's own name left out), if there
    /// is one, until the page takes it. A later link replaces one that was not taken. Returns
    /// whether there was one. Nothing is looked up or contacted, and the link is not logged:
    /// it holds the invitation's secret.
    pub fn keep_opened_link(&self, arguments: impl IntoIterator<Item = String>) -> bool {
        let Some(link) = crate::opened_link(arguments) else { return false };
        *self.0.opened_link.lock().unwrap_or_else(PoisonError::into_inner) = Some(link);
        true
    }

    /// A second start of Orca: a link was opened outside it, or it was started again while it
    /// sat in the tray. `arguments` is what that start was given, the program's own path first.
    /// Any program of the same person can send such arguments, so they are trusted no more than
    /// those of a first start. The front end brings its window forward afterwards.
    pub fn second_start(&self, arguments: Vec<String>) {
        if self.keep_opened_link(arguments.into_iter().skip(1)) {
            self.0.bus.emit(Event::InvitationOpened);
        }
    }

    /// Quit was chosen on the tray icon. In a Pod the page asks first, because quitting ends
    /// the Pod for the other person too: the front end brings its window forward and the page
    /// is told ([`Event::QuitAsked`]). Otherwise the program ends.
    pub fn quit_from_tray(&self) {
        if self.0.pods.live() {
            self.0.bus.emit(Event::QuitAsked);
        } else {
            self.0.host.exit(0);
        }
    }

    /// The window was asked to close. Closing does not end a Pod: the window goes out of sight
    /// and the tray icon brings it back. The first close of a run goes to the page, which says
    /// so once to somebody who has not read it yet and then closes again, so a page that does
    /// not answer cannot keep the window open.
    pub fn close_requested(&self) -> CloseAction {
        if !self.0.pods.live() {
            return CloseAction::Close;
        }
        if self.0.close_asked.swap(true, Ordering::SeqCst) {
            CloseAction::Hide
        } else {
            self.0.bus.emit(Event::CloseAsked);
            CloseAction::Ask
        }
    }

    /// An entry of the tray menu was chosen: play, pause or resync go to the Pod from here and
    /// not through the page, because the page of a window nobody sees runs slowly. When the Pod
    /// refuses, the page is told ([`Event::PodRefused`]) and the front end brings its window
    /// forward, because a menu that has closed cannot say why.
    fn tray_command(&self, command: Command) {
        let app = self.clone();
        self.spawn(async move {
            if let Err(refusal) = app.0.pods.command(command).await {
                app.0.bus.emit(Event::PodRefused(refusal));
            }
        });
    }

    /// The play or pause entry was chosen. What is sent is what the entry said when it was
    /// chosen; an entry greyed out sends nothing.
    pub fn tray_toggle(&self) {
        match self.tray_lines().map(|lines| lines.toggle) {
            Some(crate::tray::Toggle::Play) => self.tray_command(Command::Play),
            Some(crate::tray::Toggle::Pause) => self.tray_command(Command::Pause),
            Some(crate::tray::Toggle::Off(_)) | None => {}
        }
    }

    /// The resync entry was chosen.
    pub fn tray_resync(&self) {
        self.tray_command(Command::Resync);
    }

    /// The leave or end entry was chosen. Leaving goes through the page: it asks first when
    /// somebody else is in the Pod, and it shows the screen that follows.
    pub fn tray_leave(&self) {
        self.0.bus.emit(Event::LeaveAsked);
    }

    /// Whether this window is in a Pod that has not ended.
    pub fn in_pod(&self) -> bool {
        self.0.pods.live()
    }

    // The commands. The names and the types are those of the page's commands.

    /// `startup_state`: the loading window asks where startup stands, once, after it began to
    /// listen for changes.
    pub fn startup_state(&self) -> Snapshot {
        self.tracker().snapshot()
    }

    /// `splash_painted`: the loading window has drawn a frame with that state on it. The main
    /// window is not created before this, so the stages that follow are seen as they complete.
    pub fn splash_painted(&self) {
        let news = self.update_tracker(|tracker, now| {
            tracker.splash_painted(now);
        });
        self.announce(news);
    }

    /// `interface_ready`: the interface built its screen. This is the last startup stage.
    pub fn interface_ready(&self) {
        if crate::dev_fault("ORCA_DEV_HOLD_INTERFACE") {
            return;
        }
        self.advance(Stage::Interface);
    }

    /// `quit_app`: the button the loading window offers when startup stalls or fails. The shell
    /// turns a failed start into a failure code, whatever is asked for here.
    pub fn quit_app(&self) {
        self.0.host.exit(0);
    }

    /// `app_info`.
    pub fn app_info(&self) -> AppInfo {
        AppInfo {
            name: "Orca",
            version: env!("CARGO_PKG_VERSION"),
            debug_build: cfg!(debug_assertions),
            protocol: String::from_utf8_lossy(orca_protocol::ALPN_POD).into_owned(),
            protocol_minor: orca_protocol::MINOR,
            webview: self.0.host.webview_version(),
            startup: self.tracker().snapshot(),
        }
    }

    /// `player_status`: which players are open, for the music player choice. Reading the two
    /// lists blocks for a few milliseconds, so a UI thread awaits this elsewhere.
    pub async fn player_status(&self) -> Result<Vec<players::PlayerStatus>, String> {
        players::status_with_ports().await
    }

    /// `open_player`: the "Open Spotify" and "Open TIDAL" buttons.
    pub async fn open_player(&self, player: players::Player) -> Result<(), String> {
        players::open(player).await
    }

    /// `restart_player`: the "Restart Spotify" and "Restart TIDAL" buttons: close the player
    /// and start it with its debugging port, so that Orca can load exact tracks through the
    /// player's page.
    pub async fn restart_player(&self, player: players::Player) -> Result<(), String> {
        players::restart(player).await
    }

    /// Allow manual Spotify queue entries to move into the current Pod.
    pub fn set_spotify_queue(&self, enabled: bool) {
        self.0.pods.spotify_queue.send_replace(enabled);
    }

    /// `pod_create`.
    pub async fn pod_create(
        &self,
        player: players::Player,
        name: String,
        hue: u16,
    ) -> Result<(), pod::StartFailure> {
        self.0.pods.start(self, player, name, hue, None).await
    }

    /// `pod_join`.
    pub async fn pod_join(
        &self,
        player: players::Player,
        name: String,
        hue: u16,
        invitation: String,
    ) -> Result<(), pod::StartFailure> {
        self.0.pods.start(self, player, name, hue, Some(invitation)).await
    }

    /// `pod_command`: everything the page asks of its Pod goes through here. The engine answers
    /// each request, and a refusal comes back with its reason.
    pub async fn pod_command(&self, mut command: Command) -> Result<(), Refusal> {
        if let Command::Rename { name } = &mut command {
            *name = self.profile_name(name);
        }
        self.0.pods.command(command).await
    }

    /// `pod_view`: the Pod as it stands, for a page that has just loaded. Changes arrive as
    /// [`Event::PodView`] after that.
    pub async fn pod_view(&self) -> Option<PodView> {
        self.0.pods.view().await
    }

    /// `pod_telemetry`.
    pub async fn pod_telemetry(&self) -> Option<Telemetry> {
        self.0.pods.telemetry().await
    }

    /// `pod_reach`.
    pub async fn pod_reach(&self) -> Option<pod::Reach> {
        self.0.pods.reach().await
    }

    /// `pod_close`: leaves or ends the Pod and forgets it, so the window is free for another.
    pub async fn pod_close(&self) {
        self.0.pods.close().await;
        // Web Control is a remote for the Pod, so it stops when the Pod ends.
        self.0.webcontrol.stop().await;
        // The service is told on its own task, so leaving never waits for it.
        let app = self.clone();
        self.spawn(async move { app.0.friends.pod_closed(&app).await });
    }

    /// `clear_matches`: removes what Orca keeps about which track on one service is which on the
    /// other, and says how many files that was. Refused during a Pod, whose resolver holds the
    /// matches in memory and would write them out again.
    pub fn clear_matches(&self) -> Result<u32, String> {
        if self.0.pods.live() {
            return Err("in_pod".to_owned());
        }
        let folder = pod::cache_folder(self).ok_or("Orca's data folder cannot be opened")?;
        pod::forget_matches(&folder).map_err(|error| error.to_string())
    }

    /// A development binary must never become the registered program.
    pub fn installation_state(&self) -> Result<Option<InstallationState>, String> {
        if cfg!(debug_assertions) {
            return Ok(None);
        }
        orca_install::installed()
            .map(|copy| Some(InstallationState { version: copy.map(|(_, version)| version) }))
            .map_err(|error| error.to_string())
    }

    fn change_installation(&self) -> Result<tokio::sync::MutexGuard<'_, ()>, String> {
        if cfg!(debug_assertions) {
            return Err("debug_build".to_owned());
        }
        if self.in_pod() {
            return Err("in_pod".to_owned());
        }
        self.0.updates.begin_change()
    }

    /// The waiting child does not touch WebView2 until the current process exits.
    pub fn install_orca(&self) -> Result<(), String> {
        let _guard = self.change_installation()?;
        orca_install::install_current(Self::start_replacement)
            .map_err(|error| error.to_string())?;
        self.finish_replacement()
    }

    pub fn uninstall_orca(&self) -> Result<(), String> {
        let _guard = self.change_installation()?;
        orca_install::uninstall_current().map_err(|error| error.to_string())?;
        self.0.host.exit(0);
        Ok(())
    }

    /// `desktop_shortcut`: read or change only the installed copy's desktop shortcut.
    pub fn desktop_shortcut(&self, enabled: Option<bool>) -> Result<Option<bool>, String> {
        orca_install::desktop_shortcut(enabled).map_err(|error| error.to_string())
    }

    /// `update_check`: asks the release page whether a newer version is published.
    pub async fn update_check(&self, installed: bool) -> Result<update::UpdateState, String> {
        update::check(&self.0.updates, installed).await
    }

    /// `update_install`: installs the version the last check found and starts Orca again.
    /// During a Pod it is refused with `in_pod` until the person has said yes to ending the Pod
    /// (`end_pod`), which the page asks: "Updating will end the current Pod. Are you sure?"
    /// Progress arrives as [`Event::UpdateProgress`]. On success the program starts its new
    /// version and ends, so this does not return.
    pub async fn update_install(
        &self,
        end_pod: Option<bool>,
        installed: bool,
    ) -> Result<(), String> {
        if self.0.pods.live() {
            if installed || end_pod != Some(true) {
                return Err("in_pod".to_owned());
            }
            log::info!(target: "orca::update", "ending the Pod to update, as asked");
            self.0.pods.close().await;
            let _ =
                tokio::time::timeout(Duration::from_secs(2), self.0.friends.pod_closed(self)).await;
        }
        let _guard = self.0.updates.begin_change()?;
        let program = update::install(self, &self.0.updates, installed).await?;
        Self::start_replacement(&program)
            .map_err(|error| format!("the new version did not start: {error}"))?;
        self.finish_replacement()
    }

    /// The replacement waits for this process to exit before opening its window.
    /// Two copies sharing the same browser caused WebView2 error 0x8007139F.
    fn start_replacement(program: &std::path::Path) -> std::io::Result<()> {
        let mut child = std::process::Command::new(program);
        if let Some(folder) = program.parent() {
            child.current_dir(folder);
        }
        child.arg(format!("{AFTER_UPDATE}{}", std::process::id())).spawn().map(drop)
    }

    fn finish_replacement(&self) -> ! {
        self.0.host.before_exit();
        std::process::exit(0)
    }

    /// `friends_state`: whether friends are on, what is shown, and the Orca id.
    pub fn friends_state(&self) -> friends::FriendsState {
        self.0.friends.state()
    }

    /// `friends_set`: turns friends, online status and the Pod listing on or off, with the name
    /// and color to show.
    #[allow(clippy::too_many_arguments)]
    pub async fn friends_set(
        &self,
        on: bool,
        show_online: bool,
        list_pod: bool,
        share_stats: Option<bool>,
        name: String,
        hue: u16,
    ) -> Result<friends::FriendsState, String> {
        self.0.friends.set(self, on, show_online, list_pod, share_stats, name, hue).await
    }

    /// `friends_stats`: one friend's page: time together as the service keeps it and as this
    /// computer counted it.
    pub async fn friends_stats(&self, id: String) -> Result<friends::FriendStats, String> {
        self.0.friends.stats(&id).await
    }

    /// `friends_summary`: the Friends tab's header: this month's Pod time and the friend of the
    /// month.
    pub async fn friends_summary(&self) -> Result<friends::FriendsSummary, String> {
        self.0.friends.summary().await
    }

    /// `friends_forget`: deletes the Orca id and everything the service and this computer hold
    /// about it.
    pub async fn friends_forget(&self) -> Result<(), String> {
        self.0.friends.forget().await
    }

    /// `friends_list`: friends, with the time spent together, and requests both ways.
    pub async fn friends_list(&self) -> Result<friends::FriendsPage, String> {
        self.0.friends.list().await
    }

    /// `friends_code`: a new friend code, good for a day.
    pub async fn friends_code(&self) -> Result<orca_friends::FriendCode, String> {
        self.0.friends.code().await
    }

    /// `friends_ask`: asks to be friends, by a code someone gave or by the id of someone in the
    /// Pod.
    pub async fn friends_ask(
        &self,
        code: Option<String>,
        id: Option<String>,
    ) -> Result<orca_friends::Asked, String> {
        self.0.friends.ask(code, id).await
    }

    /// `friends_answer`: accepts or declines a friend request.
    pub async fn friends_answer(&self, id: String, accept: bool) -> Result<(), String> {
        self.0.friends.answer(&id, accept).await
    }

    /// `friends_remove`: ends a friendship, or takes back a request.
    pub async fn friends_remove(&self, id: String) -> Result<(), String> {
        self.0.friends.remove(&id).await
    }

    /// `friends_picture`: a friend's picture, or a listed host's. An empty answer means there is
    /// none.
    pub async fn friends_picture(&self, id: String) -> Result<Vec<u8>, String> {
        self.0.friends.picture(&id).await
    }

    /// `listed_pods`: the Pods their hosts listed under Join a Pod.
    pub async fn listed_pods(&self) -> Result<Vec<orca_friends::ListedPod>, String> {
        self.0.friends.listed().await
    }

    /// `listed_ask`: the invitation of a listed Pod. The host chooses whether to approve joins.
    pub async fn listed_ask(&self, host: String) -> Result<String, String> {
        self.0.friends.ask_to_join(&host).await
    }

    /// `license_notices`: the license texts, for the settings to show. `missing` when this copy
    /// came without the file, as the program without an installer does.
    pub fn license_notices(&self) -> Result<String, String> {
        let mut places = Vec::new();
        if let Some(folder) = self.0.host.resource_dir() {
            places.push(folder.join(NOTICES));
        }
        // A development build reads what `scripts/notices/build.mjs` last wrote, if anything.
        #[cfg(debug_assertions)]
        places.push(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/notices")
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

    /// `library_state`: whether a service's library can be shown, and whether a new sign-in is
    /// needed first.
    pub async fn library_state(&self, player: players::Player) -> library::LibraryState {
        self.0.accounts.library_state(player).await
    }

    /// `library_playlists`: the listener's playlists at a service, a page at a time.
    pub async fn library_playlists(
        &self,
        player: players::Player,
        from: Option<String>,
    ) -> Result<library::ShelfPage, library::LibraryFailure> {
        self.0.accounts.playlists(player, from).await
    }

    /// `library_albums`: the albums the listener saved at a service, a page at a time.
    pub async fn library_albums(
        &self,
        player: players::Player,
        from: Option<String>,
    ) -> Result<library::ShelfPage, library::LibraryFailure> {
        self.0.accounts.albums(player, from).await
    }

    /// `library_tracks`: the tracks of a playlist, an album or the liked songs, a page at a
    /// time.
    pub async fn library_tracks(
        &self,
        player: players::Player,
        kind: orca_catalog::ShelfKind,
        id: String,
        from: Option<String>,
    ) -> Result<library::TrackPage, library::LibraryFailure> {
        self.0.accounts.shelf_tracks(player, kind, id, from).await
    }

    /// `library_find`: tracks, albums and artists for a search text, on the listener's own
    /// sign-in.
    pub async fn library_find(
        &self,
        player: players::Player,
        query: String,
    ) -> Result<library::Found, library::LibraryFailure> {
        orca_diag::usage::count(|counts| counts.searches += 1);
        self.0.accounts.find(player, query).await
    }

    /// `library_artist`: an artist's page.
    pub async fn library_artist(
        &self,
        player: players::Player,
        id: String,
    ) -> Result<library::Artist, library::LibraryFailure> {
        self.0.accounts.artist(player, id).await
    }

    /// `library_liked`: which of these tracks the listener liked.
    pub async fn library_liked(
        &self,
        player: players::Player,
        ids: Vec<String>,
    ) -> Result<Vec<bool>, library::LibraryFailure> {
        self.0.accounts.liked(player, ids).await
    }

    /// `library_like`: likes a track, or takes the like back. Only on the listener's press.
    pub async fn library_like(
        &self,
        player: players::Player,
        id: String,
        on: bool,
    ) -> Result<(), library::LibraryFailure> {
        self.0.accounts.like(player, id, on).await
    }

    /// `library_add`: adds tracks to one of the listener's playlists. Only on the listener's
    /// press.
    pub async fn library_add(
        &self,
        player: players::Player,
        playlist: String,
        ids: Vec<String>,
    ) -> Result<(), library::LibraryFailure> {
        self.0.accounts.add_to_playlist(player, playlist, ids).await
    }

    /// `accounts`: how the sign-in to each music service stands. Spotify and YouTube Music have
    /// none in Orca: each counts as signed in while its window runs with the port Orca opens
    /// (decision 0015, decision 0020).
    pub async fn accounts(&self) -> Vec<accounts::Account> {
        let mut list = self.0.accounts.list();
        for account in list.iter_mut().filter(|account| account.through_player) {
            account.signed_in = orca_players::attach::reachable(account.player.kind()).await;
        }
        list
    }

    /// `account_sign_in`: opens a service's sign-in page in the browser and waits for it, three
    /// minutes at most.
    pub async fn account_sign_in(
        &self,
        player: players::Player,
    ) -> Result<(), accounts::SignInFailure> {
        self.0.accounts.sign_in(player).await
    }

    /// `discord_account`: how the Discord sign-in (for the Discord picture) stands.
    pub fn discord_account(&self) -> accounts::DiscordAccount {
        self.0.accounts.discord_state()
    }

    /// `discord_sign_in`: opens Discord's sign-in page in the browser, asking for `identify`
    /// only, and waits for it.
    pub async fn discord_sign_in(&self) -> Result<(), accounts::SignInFailure> {
        self.0.accounts.discord_sign_in().await
    }

    /// `discord_sign_out`: forgets the Discord sign-in. The kept picture stays.
    pub async fn discord_sign_out(&self) -> Result<(), String> {
        self.0.accounts.discord_sign_out().await
    }

    /// `discord_picture`: the listener's Discord picture as Discord has it now, as the original
    /// file. Fails as [`Self::account_picture`] does.
    pub async fn discord_picture(&self) -> Result<Vec<u8>, String> {
        self.0.accounts.discord_picture().await.map_err(picture_failure)
    }

    /// `account_cancel`: ends the wait of a sign-in that was started.
    pub fn account_cancel(&self) {
        self.0.accounts.cancel();
    }

    /// `account_sign_out`: forgets the listener at a service.
    pub async fn account_sign_out(&self, player: players::Player) -> Result<(), String> {
        self.0.accounts.sign_out(player).await
    }

    /// `account_picture`: the profile picture of the listener's account at a service, as the
    /// original file. Fails with `not_signed_in`, `sign_in_again` (the kept TIDAL sign-in lacks
    /// the scope for it), `no_picture` or `network: <why>`.
    pub async fn account_picture(&self, player: players::Player) -> Result<Vec<u8>, String> {
        self.0.accounts.picture(player).await.map_err(picture_failure)
    }

    /// `avatar_save`: keeps the picture the person chose, already shrunk by the interface to a
    /// small WebP. `source` is the service it came from (`spotify`, `tidal` or `discord`).
    pub fn avatar_save(&self, source: &str, bytes: &[u8]) -> Result<(), String> {
        let source = avatar::Source::parse(source)
            .ok_or_else(|| "the source is spotify, tidal or discord".to_owned())?;
        avatar::save(self, source, bytes)?;
        if source != avatar::Source::Liminal {
            self.0.liminal.clear_window_picture();
        }
        Ok(())
    }

    /// `avatar_get`: the kept picture and the service it came from, or nothing.
    pub fn avatar_get(&self) -> Option<avatar::Saved> {
        if let Some(bytes) = self.0.liminal.window_picture() {
            return Some(avatar::Saved {
                source: Some(avatar::Source::Liminal),
                bytes: bytes.to_vec(),
            });
        }
        avatar::get(self)
    }

    /// A private picture lasts only for the signed-in window that supplied it.
    pub fn liminal_window_picture(&self, session: u64, picture: Option<&[u8]>) -> bool {
        if picture.is_some_and(|bytes| avatar::check(bytes).is_err()) {
            return false;
        }
        self.0.liminal.set_window_picture(session, picture)
    }

    /// `avatar_restore_own`: a Liminal member's picture was kept for the listener; their own
    /// comes back, or none. Whether the kept picture changed.
    pub fn avatar_restore_own(&self) -> Result<bool, String> {
        avatar::restore_own(self)
    }

    /// `avatar_clear`: removes the kept picture.
    pub fn avatar_clear(&self) -> Result<(), String> {
        avatar::clear(self)?;
        self.0.liminal.clear_window_picture();
        Ok(())
    }

    /// `log_page`: a line from the page for Orca's log: an error the page caught, mostly. Cut to
    /// 2000 characters; the log scrubs it like every other line.
    pub fn log_page(&self, level: &str, message: &str) {
        let message: String = message.chars().take(2000).collect();
        orca_diag::logfile::page(level, &message);
    }

    /// `logs_preview`: what "Send logs" would send, for the window to show first.
    pub fn logs_preview(&self) -> diag::LogsPreview {
        diag::logs_preview()
    }

    /// `logs_send`: sends the log with what the listener typed. Gives back the service's
    /// reference.
    pub async fn logs_send(&self, note: String, reply_to: String) -> Result<String, String> {
        diag::logs_send(diag::Typed { note, reply_to }).await
    }

    /// `crash_pending`: the oldest note about an earlier run that ended badly, if there is one.
    pub fn crash_pending(&self) -> Option<orca_diag::crash::Note> {
        diag::crash_pending()
    }

    /// `crash_send`: sends a crash note with what the listener typed, then removes it.
    pub async fn crash_send(
        &self,
        id: String,
        note: String,
        reply_to: String,
        with_log: bool,
    ) -> Result<String, String> {
        diag::crash_send(id, diag::Typed { note, reply_to }, with_log).await
    }

    /// `crash_forget`: throws a crash note away unsent.
    pub fn crash_forget(&self, id: &str) {
        diag::crash_forget(id);
    }

    /// `lyrics_state`: whether the synced lyrics are on, and what the panel shows now.
    pub fn lyrics_state(&self) -> lyrics::Update {
        self.0.lyrics.update()
    }

    /// `lyrics_set`: turns the synced lyrics on or off (off unless the listener turned them on,
    /// docs/decisions/0029). On, this copy asks lrclib.net for the current track's lyrics, and
    /// for each track after it. Off, it asks for nothing and drops what it held.
    pub async fn lyrics_set(&self, on: bool) {
        let view = if on { self.pod_view().await } else { None };
        self.0.lyrics.set_on(on, view.as_ref(), &self.0.runtime);
    }

    /// `usage_state`: whether the usage counts are on, and what the next report would hold.
    pub fn usage_state(&self) -> diag::UsageState {
        diag::usage_state()
    }

    /// `usage_set`: switches the usage counts on or off.
    pub fn usage_set(&self, on: bool) {
        diag::usage_set(on);
    }

    /// The compact player was switched on: counts it, when the usage counts are on. The window
    /// part of `compact_player` is the front end's.
    pub fn compact_player_used(&self) {
        orca_diag::usage::count(|counts| counts.compact_player += 1);
    }

    /// `web_control_theme`: the app's look, for the phone of Web Control to wear (webcontrol.rs,
    /// `theme_of`).
    pub fn web_control_theme(&self, theme: &serde_json::Value) {
        self.0.webcontrol.set_theme(theme);
    }

    /// `discord_set`: Orca in Discord's activity status (discord.rs): what the page wants shown.
    pub fn discord_set(&self, on: bool, pod: Option<(u8, u8)>) {
        self.0.discord.set(discord::Wanted { on, pod });
    }

    /// Starts the Liminal sync's worker. It reads nothing until a profile is connected.
    /// [`Self::start_services`] calls it; a run that wants only this worker (the live check of the
    /// co-fronting picture) calls it alone. Once.
    pub fn start_liminal(&self) {
        let folder = self.0.host.data_dir().map(|dir| dir.join("liminal"));
        match crate::liminal::Reader::new(folder.clone()) {
            Ok(reader) => self.0.liminal.start(
                &self.0.runtime,
                reader,
                folder,
                Arc::new(crate::liminal::OrcaWindow),
            ),
            Err(_) => log::warn!(target: "orca::liminal", "the Liminal sync could not start"),
        }
    }

    /// `liminal_connect`: the public Liminal profile named by `username` is followed (or none,
    /// with `None`). The address is read by [`crate::liminal::parse_profile_url`] first.
    pub fn liminal_connect(&self, username: Option<&str>) {
        self.0.liminal.connect(username);
    }

    /// `liminal_sign_in`: Liminal's own window is read from now on (it is opened by
    /// [`Self::liminal_open_window`]). The listener signs in in the window, not in Orca.
    pub fn liminal_sign_in(&self) {
        self.0.liminal.sign_in();
    }

    /// Ask Chrome for this session only, after the listener chooses it.
    pub fn liminal_use_chrome(&self) {
        self.0.liminal.use_chrome();
    }

    /// `liminal_open_window`: opens Liminal's own window (Edge, a profile of Orca's, a port on
    /// the loopback address). A copy run for tests and the laboratory (`quiet_accounts`) opens
    /// no window.
    pub async fn liminal_open_window(&self) -> Result<(), String> {
        if self.0.config.quiet_accounts {
            return Ok(());
        }
        // A window that is open, minimized since the listener signed in, is brought back.
        if orca_players::attach::liminal_window::show().await.is_ok() {
            return Ok(());
        }
        orca_players::open_liminal_window().await.map_err(|error| error.to_string())
    }

    /// `liminal_sign_out`: Orca stops reading the window. Nothing of the window is cleared.
    pub fn liminal_sign_out(&self) {
        self.0.liminal.sign_out();
    }

    /// `liminal_state`: what the Liminal sync knows now.
    pub fn liminal_state(&self) -> crate::liminal::State {
        self.0.liminal.state()
    }

    /// Resolve the name at the point of use. A join may have waited for an invitation.
    pub fn profile_name(&self, own: &str) -> String {
        self.0.liminal.shared_name().unwrap_or_else(|| own.to_owned())
    }

    /// Use the fronting members' names from this reading, or None to stop sharing.
    /// Returns whether the name changed.
    pub fn liminal_share_name(&self, version: Option<u64>) -> bool {
        self.0.liminal.set_shared_name(version)
    }

    /// `liminal_hold`: a picture of a system as if it had been read, for tests and the
    /// laboratory.
    pub fn liminal_hold(&self, snapshot: crate::liminal::Snapshot) {
        self.0.liminal.hold(snapshot);
    }

    /// `liminal_picture`: the bytes of a Liminal member's picture, the original.
    pub async fn liminal_picture(&self, address: &str) -> Result<Vec<u8>, String> {
        self.0.liminal.picture(address).await.map_err(|_| "liminal picture".to_owned())
    }

    /// `discord_state`: whether this copy can show Orca in Discord, and whether Discord has it
    /// now.
    pub fn discord_state(&self) -> discord::DiscordState {
        self.0.discord.state()
    }

    /// `open_page`: opens one of the few addresses outside Orca the page may open, by name.
    /// Anything else is refused.
    pub fn open_page(&self, page: &str) -> Result<(), String> {
        let (_, address) =
            PAGES.iter().find(|(name, _)| *name == page).ok_or("not a page Orca opens")?;
        accounts::open_in_browser(address)
    }

    /// `link_shorten`: the short form of the Pod's invitation link, for `Copy link`. Leaves the
    /// sealed invitation with the report service (short_link.rs). The page falls back to the
    /// long link on an error.
    pub async fn link_shorten(&self, link: &str) -> Result<String, String> {
        self.0.shortened.shorten(link).await
    }

    /// `sync_presets`: the named sets of sync values and their ranges.
    pub fn sync_presets(&self) -> pod::Presets {
        pod::Presets::get()
    }

    /// `webcontrol_start`: turns Web Control on: starts the local server and returns the address
    /// and token for the QR code (docs/decisions/0016-web-control-from-a-phone.md).
    pub async fn webcontrol_start(
        &self,
        mode: webcontrol::Mode,
    ) -> Result<webcontrol::Opened, String> {
        self.0.webcontrol.start(self.clone(), mode).await
    }

    /// `webcontrol_stop`: turns Web Control off.
    pub async fn webcontrol_stop(&self) {
        self.0.webcontrol.stop().await;
    }

    /// `webcontrol_opened`: what Web Control is serving now, if it is on.
    pub async fn webcontrol_opened(&self) -> Option<webcontrol::Opened> {
        self.0.webcontrol.opened().await
    }

    /// `sky_locate`: the computer's own latitude and longitude from the Windows location
    /// service, for the live sky (docs/design/live-sky.md). It is read here and handed to the
    /// interface, which keeps it on this computer and never sends it. Fails with a reason the
    /// interface shows when location is off or not allowed for apps, so the listener can set a
    /// place by hand instead.
    pub async fn sky_locate(&self) -> Result<[f64; 2], String> {
        use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};

        // The reasons are codes. The interface has the words (strings/settings.ts,
        // skyLocateFailed).
        let failed = |_| "unavailable".to_string();
        let access = Geolocator::RequestAccessAsync().map_err(failed)?.await.map_err(failed)?;
        if access != GeolocationAccessStatus::Allowed {
            return Err("off".to_string());
        }
        let locator = Geolocator::new().map_err(failed)?;
        let position = locator.GetGeopositionAsync().map_err(failed)?.await.map_err(failed)?;
        let point = position
            .Coordinate()
            .and_then(|c| c.Point())
            .and_then(|p| p.Position())
            .map_err(failed)?;
        Ok([point.Latitude, point.Longitude])
    }

    /// `track_search`.
    pub async fn track_search(&self, query: &str) -> Result<Vec<pod::Hit>, pod::FindFailure> {
        orca_diag::usage::count(|counts| counts.searches += 1);
        self.0.pods.search(query).await
    }

    /// `track_link`.
    pub async fn track_link(&self, text: &str) -> Result<pod::Linked, pod::FindFailure> {
        orca_diag::usage::count(|counts| counts.links_pasted += 1);
        self.0.pods.link(text).await
    }

    /// `cover`: the bytes of a cover from a music service's image host.
    pub async fn cover(&self, address: &str) -> Result<Vec<u8>, String> {
        self.0.pods.cover(address).await
    }

    /// `sky_map`: the bytes of the night sky's finer map for a window that needs `level`
    /// (skymap.rs), once the work started at launch has the maps on disk. Empty when no finer
    /// map is needed or held.
    pub async fn sky_map(&self, level: u32) -> Result<Vec<u8>, String> {
        skymap::map(self.0.skymaps.clone(), level).await
    }

    /// `player_cover`: the bytes of the cover the player shows with `title`. An empty answer
    /// means there is none. Blocks for a moment: call it off the UI thread.
    pub fn player_cover(&self, player: players::Player, title: &str) -> Result<Vec<u8>, String> {
        Ok(cover::shown(player, title)?.unwrap_or_default())
    }

    /// `quit_orca`: the page's answer to [`Event::QuitAsked`]: leave or end the Pod, then quit.
    pub async fn quit_orca(&self) {
        self.0.pods.close().await;
        let _ = tokio::time::timeout(Duration::from_secs(2), self.0.friends.pod_closed(self)).await;
        self.0.host.exit(0);
    }

    /// `take_invitation`: the invitation link that was opened outside Orca, handed out once. The
    /// page asks when it starts and whenever [`Event::InvitationOpened`] reaches it.
    pub fn take_invitation(&self) -> Option<String> {
        self.0.opened_link.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// How a failed picture is told to the page.
fn picture_failure(error: orca_catalog::PictureError) -> String {
    use orca_catalog::PictureError;
    match error {
        PictureError::NotSignedIn => "not_signed_in".to_owned(),
        PictureError::NeedsSignInAgain => "sign_in_again".to_owned(),
        PictureError::NoPicture => "no_picture".to_owned(),
        PictureError::PlayerClosed => "player_closed".to_owned(),
        PictureError::Network(why) => format!("network: {why}"),
    }
}

#[cfg(test)]
mod pages {
    use super::PAGES;

    #[test]
    fn sponsor_opens_watchthelights_sponsors_page() {
        let found = PAGES.iter().find(|(name, _)| *name == "sponsor").map(|(_, address)| *address);
        assert_eq!(found, Some("https://github.com/sponsors/watchthelight"));
    }
}
