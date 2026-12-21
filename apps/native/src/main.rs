// <wtl> project: orca | file: apps/native/src/main.rs | author: watchthelight </wtl>
//! Orca with the native interface: the shell library (`orca-app`) and the Rust screens
//! (`orca-interface`) drawn by `orca-ui` in one program, with no WebView.
//!
//! It starts as the Tauri program does (apps/desktop/src-tauri/src/lib.rs, `run`): the log and
//! the crash notes first, one copy at a time, the shell built over this program's host, the
//! services and the supervisor started. Then the window opens and `Shell` (shell.rs, scenes.rs)
//! is what it shows. The release will rename the program; until then it is `orca-native`.
//! docs/plans/native-app-2.6.md says how the parts fit and what is not done.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adding;
mod artfade;
mod carry;
mod covers;
mod dev;
mod dial;
mod discord_call;
mod finds;
mod gaps;
mod heart;
mod host;
mod icon;
mod inbox;
mod installation;
mod invite_link;
mod leveldb;
mod library;
mod localtime;
mod looker;
mod lyrics;
mod marks;
mod more;
mod more_cofront;
mod more_focus;
mod more_liminal;
mod more_logs;
mod more_pages;
mod more_picture;
mod notice;
mod phone;
mod picture;
mod pictures;
mod podrow;
mod question;
mod queue_news;
mod reorder;
mod router;
mod scenes;
mod shell;
mod single;
mod stagefx;
mod store;
mod tray;
mod whohas;
mod words;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use orca_app::{App, Config, StartupDriver};
use orca_ui::window::{Options, run};

use crate::dev::Dev;
use crate::host::NativeHost;
use crate::inbox::{Inbox, Msg};
use crate::marks::Marks;
use crate::shell::{LEAST, Shell};
use crate::store::Store;

/// What the startup supervisor asks of the windows. The window of this program exists from the
/// start and shows itself when its first frame is drawn, so there is nothing for it to do.
struct Driver;

impl StartupDriver for Driver {
    fn open_main(&self) -> Result<(), String> {
        if orca_app::dev_fault("ORCA_DEV_FAIL_MAIN") {
            return Err("a development switch asked for this failure".into());
        }
        Ok(())
    }

    fn show_main(&self) -> Result<(), String> {
        Ok(())
    }

    fn close_splash(&self) {}
}

fn main() -> ExitCode {
    // The installer's roles come first, as in the WebView program's main: the running download
    // installs or updates Orca, an installed copy started with `--uninstall` removes it. A
    // normal start of an installed copy only reads its own entry and returns.
    if let Some(code) = orca_install::run() {
        return code;
    }
    let launched = Instant::now();
    // An argument that is not valid Unicode is no link, and `std::env::args` would end the
    // program over one.
    let arguments: Vec<String> =
        std::env::args_os().filter_map(|argument| argument.into_string().ok()).collect();
    // The log and the crash notes first, so that whatever happens next is written down.
    orca_app::diag::start();
    orca_app::wait_for_replaced_copy();
    // What an update left beside the program, now that the old program no longer runs.
    orca_app::update::clear_leftover();
    let held = if orca_app::dev_many() {
        None
    } else {
        match single::claim(&arguments) {
            single::Claim::Second => return ExitCode::SUCCESS,
            single::Claim::First(held) => Some(held),
        }
    };

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("orca-runtime")
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            log::warn!(target: "orca::shell", "could not start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let marks = Arc::new(Marks::new(launched));
    let host = Arc::new(NativeHost::default());
    let core = App::new(
        Arc::clone(&host) as Arc<dyn orca_app::Host>,
        runtime.handle().clone(),
        Config::from_env(launched),
    );
    core.keep_opened_link(arguments.iter().skip(1).cloned());
    // Only a first start gets here, so the scheme is written by it alone.
    orca_app::scheme::register();

    let inbox = Arc::new(Inbox::default());
    {
        let inbox = Arc::clone(&inbox);
        core.on_event(move |event| {
            // A stalled or failed start is said in a message box (notice.rs).
            notice::watch(event);
            inbox.post(Msg::Event(event.clone()));
        });
    }
    if held.is_some() {
        let (shell, inbox) = (core.clone(), Arc::clone(&inbox));
        let listening = single::listen(move |arguments| {
            shell.second_start(arguments);
            if let Some(waker) = inbox.waker() {
                waker.show();
            }
        });
        if let Err(error) = listening {
            log::warn!(target: "orca::shell", "could not listen for second starts: {error}");
        }
    }
    core.start_services();
    {
        let supervised = core.clone();
        let spawned = std::thread::Builder::new()
            .name("orca-startup".into())
            .spawn(move || supervised.supervise(&Driver));
        if let Err(error) = spawned {
            log::warn!(target: "orca::shell", "could not start the supervisor: {error}");
        }
    }

    let dev = Dev::from_env();
    let mut store = Store::open(host::data_folder().as_deref());
    // What 2.5.6's page kept comes into the profile once, before anything reads it (carry.rs).
    {
        let started = Instant::now();
        let data = host::data_folder();
        let webview = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").map(std::path::PathBuf::from);
        let places = carry::folders(data.as_deref(), webview.as_deref());
        let outcome = carry::run(&mut store, &places);
        if !matches!(outcome, carry::Outcome::AlreadyDone | carry::Outcome::NoFolder) {
            log::info!(target: "orca::shell", "carry-over {outcome:?} in {:?}", started.elapsed());
        }
    }
    let least = match dev.size {
        Some((w, h)) => (LEAST.0.min(w), LEAST.1.min(h)),
        None => LEAST,
    };
    let options = Options {
        title: "Orca".into(),
        size: dev.size.unwrap_or((1100.0, 740.0)),
        min_size: least,
        at: dev.at,
        icon: icon::rgba(64).map(|pixels| (pixels, 64, 64)),
        ..Options::default()
    };
    let mut shell = Shell::new(core.clone(), Arc::clone(&inbox), store, dev, marks);
    // The installer leaves a note when it replaced an older Orca. Reading it clears it, so
    // only this start says it. One registry read, and only an installed copy has the entry.
    if let Some(version) = orca_install::take_replaced() {
        shell.say_replaced(&version);
    }
    let attached = (Arc::clone(&inbox), Arc::clone(&host));
    let ran = run(options, shell, move |waker| {
        attached.1.attach(waker.clone());
        attached.0.attach(waker);
    });
    let failed = core.has_failed();
    // What is still running on the runtime ends with the program.
    runtime.shutdown_background();
    match ran {
        Err(error) => {
            eprintln!("orca: {error}");
            log::warn!(target: "orca::shell", "could not run: {error}");
            // The loading window's "Loading stopped", for a window that could not be made.
            notice::window_failed(&error.to_string());
            ExitCode::FAILURE
        }
        Ok(()) if failed || host.code() != 0 => ExitCode::FAILURE,
        Ok(()) => ExitCode::SUCCESS,
    }
}
