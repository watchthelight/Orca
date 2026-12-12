// <wtl> project: orca | file: apps/desktop/src-tauri/src/lib.rs | author: watchthelight </wtl>
//! The Orca desktop shell: two windows and the commands their pages may call.
//!
//! The small `splash` window is on screen first and shows how far startup has come. Once it has
//! drawn itself the `main` window is created hidden, and it is shown when every stage in
//! [`startup`] has completed. Which window may call which command is set in `capabilities/`,
//! and `build.rs` makes that binding.
//!
//! A Pod belongs to the shell, not to the page ([`pod`]). While the window is in one, closing
//! the window hides it and the Pod goes on. The tray icon brings the window back, and quitting
//! from there is asked about first.

pub mod cover;
pub mod players;
pub mod pod;
pub mod startup;

use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::ipc::Response;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::utils::config::WindowConfig;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindowBuilder, WindowEvent};

use pod::Pods;
use startup::{FailedStep, Next, Snapshot, Stage, Tracker};

const MAIN: &str = "main";
const SPLASH: &str = "splash";
/// Event that carries a [`Snapshot`] to the pages whenever startup moves.
const PROGRESS: &str = "startup-progress";
/// Event that tells the page somebody chose Quit while the window is in a Pod. The page asks
/// before anything ends.
const QUIT_ASKED: &str = "quit-asked";

/// The words of the tray icon. They are the only text the shell itself puts on screen. The
/// page's words are in `apps/desktop/src/strings/`.
const TRAY_OPEN: &str = "Open Orca";
const TRAY_QUIT: &str = "Quit";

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
#[tauri::command(async)]
fn player_status() -> Result<Vec<players::PlayerStatus>, String> {
    players::status()
}

/// The "Open Spotify" and "Open TIDAL" buttons.
#[tauri::command(async)]
fn open_player(player: players::Player) -> Result<(), String> {
    players::open(player)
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

/// The named sets of sync values and their ranges.
#[tauri::command]
fn sync_presets() -> pod::Presets {
    pod::Presets::get()
}

/// Leaves or ends the Pod and forgets it, so the window is free for another.
#[tauri::command]
async fn pod_close(pods: State<'_, Pods>) -> Result<(), ()> {
    pods.close().await;
    Ok(())
}

#[tauri::command]
async fn track_search(
    pods: State<'_, Pods>,
    query: String,
) -> Result<Vec<pod::Hit>, pod::FindFailure> {
    pods.search(&query).await
}

#[tauri::command]
async fn track_link(pods: State<'_, Pods>, text: String) -> Result<pod::Linked, pod::FindFailure> {
    pods.link(&text).await
}

/// The bytes of a cover from a music service's image host.
#[tauri::command]
async fn cover(pods: State<'_, Pods>, address: String) -> Result<Response, String> {
    pods.cover(&address).await.map(Response::new)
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
    app.exit(0);
    Ok(())
}

/// Brings the main window back from the tray or from behind other windows.
fn show_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window(MAIN) {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
}

/// Quit was chosen on the tray icon. In a Pod the page asks first, because quitting ends the
/// Pod for the other person too.
fn quit_from_tray(app: &AppHandle) {
    if app.state::<Pods>().live() {
        show_main(app);
        if let Err(error) = app.emit(QUIT_ASKED, ()) {
            eprintln!("orca: could not ask about quitting: {error}");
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
        eprintln!("orca: took off the mute an earlier run left on {player:?}");
    }
}

/// The tray icon: a click opens the window, the menu opens it or quits.
fn tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItemBuilder::with_id("open", TRAY_OPEN).build(app)?;
    let quit = MenuItemBuilder::with_id("quit", TRAY_QUIT).build(app)?;
    let menu = MenuBuilder::new(app).items(&[&open, &quit]).build()?;
    let mut icon = TrayIconBuilder::with_id("orca")
        .tooltip("Orca")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "quit" => quit_from_tray(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(picture) = app.default_window_icon() {
        icon = icon.icon(picture.clone());
    }
    icon.build(app)?;
    Ok(())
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

/// Switches for looking at one screen at one size on a real window. Debug builds only.
///
/// - `ORCA_DEV_LAB=<state>`: open the design laboratory at that state. The laboratory is part
///   of the development server's pages only, so this does nothing with the built pages.
/// - `ORCA_DEV_SIZE=<width>x<height>`: the window's size in logical pixels.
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
    }
    if let Some((x, y)) = pair("ORCA_DEV_AT", ',') {
        config.x = Some(x);
        config.y = Some(y);
        config.center = false;
    }
}

#[cfg(not(debug_assertions))]
fn dev_window(_config: &mut WindowConfig) {}

/// `ORCA_DEV_DEBUG_PORT=<port>` opens the WebView's debugging port on the loopback address, so
/// that a test can click and type in Orca's own windows (scripts/e2e). Debug builds only: a
/// release build never reads it, and no build opens the port unless it is asked to.
///
/// Every window of one process shares a browser, and a browser takes one set of arguments,
/// so the port is added to all of them. The other arguments are the ones the WebView library
/// passes when none are given, so nothing else about the windows changes.
#[cfg(debug_assertions)]
fn dev_debug_port(config: &mut tauri::Config) {
    let port = std::env::var("ORCA_DEV_DEBUG_PORT").ok().and_then(|text| text.parse::<u16>().ok());
    let Some(port) = port.filter(|port| *port >= 1024) else { return };
    let arguments = format!(
        "--autoplay-policy=no-user-gesture-required \
         --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --remote-debugging-port={port}"
    );
    for window in &mut config.app.windows {
        window.additional_browser_args = Some(arguments.clone());
    }
}

#[cfg(not(debug_assertions))]
fn dev_debug_port(_config: &mut tauri::Config) {}

fn advance(app: &AppHandle, stage: Stage) {
    let news = app.state::<Arc<Shell>>().update(|tracker, now| {
        tracker.complete(stage, now);
    });
    announce(app, news);
}

fn announce(app: &AppHandle, news: Option<Snapshot>) {
    let Some(snapshot) = news else { return };
    if let Err(error) = app.emit(PROGRESS, snapshot) {
        eprintln!("orca: could not send startup progress: {error}");
    }
}

/// Startup cannot go on. The tracker decides whether a loading window can say so.
fn fail(app: &AppHandle, step: FailedStep, detail: String) {
    eprintln!("orca: could not start: {} ({detail})", step.id());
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
        eprintln!("orca: startup {line}");
    }
    announce(app, news);
}

/// Build the shell and run it until the last window closes. `launched` is the first thing
/// `main` reads, so the startup times count from there.
pub fn run(launched: Instant) -> ExitCode {
    let shell =
        Arc::new(Shell { launched, tracker: Mutex::new(Tracker::new()), changed: Condvar::new() });
    let mut context = tauri::generate_context!();
    dev_debug_port(context.config_mut());
    let built = tauri::Builder::default()
        .manage(Arc::clone(&shell))
        .manage(Pods::default())
        .invoke_handler(tauri::generate_handler![
            startup_state,
            splash_painted,
            interface_ready,
            quit_app,
            app_info,
            player_status,
            open_player,
            pod_create,
            pod_join,
            pod_command,
            pod_view,
            pod_telemetry,
            pod_reach,
            pod_close,
            track_search,
            track_link,
            cover,
            player_cover,
            quit_orca,
            sync_presets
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
            // tray icon brings it back.
            (MAIN, WindowEvent::CloseRequested { api, .. })
                if window.app_handle().state::<Pods>().live() =>
            {
                api.prevent_close();
                let _ = window.hide();
            }
            _ => {}
        })
        .setup(|app| {
            if let Err(error) = tray(app) {
                // Without the icon a hidden window could not be reached again, and the close
                // handler above would strand a Pod. Better not to start.
                return Err(format!("the tray icon could not be made: {error}").into());
            }
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("orca-startup".into())
                .spawn(move || supervise(&handle))?;
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("orca-leftover-mute".into())
                .spawn(move || undo_leftover_mutes(&handle))?;
            advance(app.handle(), Stage::Shell);
            Ok(())
        })
        .build(context);
    let app = match built {
        Ok(app) => app,
        Err(error) => {
            eprintln!("orca: could not start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let code = app.run_return(|_, _| {});
    // Closing the last window ends the loop with a zero, also when that window was the loading
    // window saying that startup failed. A start that failed is reported as one.
    if code != 0 || shell.tracker().has_failed() { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
