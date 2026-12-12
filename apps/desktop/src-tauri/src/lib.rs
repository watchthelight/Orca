// <wtl> project: orca | file: apps/desktop/src-tauri/src/lib.rs | author: watchthelight </wtl>
//! The Orca desktop shell: two windows and the commands their pages may call.
//!
//! The small `splash` window is on screen first and shows how far startup has come. Once it has
//! drawn itself the `main` window is created hidden, and it is shown when every stage in
//! [`startup`] has completed. Which window may call which command is set in `capabilities/`,
//! and `build.rs` makes that binding.

pub mod players;
pub mod startup;

use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::utils::config::WindowConfig;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindowBuilder, WindowEvent};

use startup::{FailedStep, Next, Snapshot, Stage, Tracker};

const MAIN: &str = "main";
const SPLASH: &str = "splash";
/// Event that carries a [`Snapshot`] to the pages whenever startup moves.
const PROGRESS: &str = "startup-progress";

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
    let built = tauri::Builder::default()
        .manage(Arc::clone(&shell))
        .invoke_handler(tauri::generate_handler![
            startup_state,
            splash_painted,
            interface_ready,
            quit_app,
            app_info,
            player_status,
            open_player
        ])
        .on_page_load(|webview, payload| {
            let app = webview.app_handle();
            match (webview.label(), payload.event()) {
                (MAIN, PageLoadEvent::Started) => advance(app, Stage::Request),
                (MAIN, PageLoadEvent::Finished) => advance(app, Stage::Page),
                _ => {}
            }
        })
        .on_window_event(|window, event| {
            if window.label() == SPLASH && matches!(event, WindowEvent::Destroyed) {
                window
                    .app_handle()
                    .state::<Arc<Shell>>()
                    .update(|tracker, _| tracker.splash_closed());
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("orca-startup".into())
                .spawn(move || supervise(&handle))?;
            advance(app.handle(), Stage::Shell);
            Ok(())
        })
        .build(tauri::generate_context!());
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
