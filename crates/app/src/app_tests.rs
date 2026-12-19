// <wtl> project: orca | file: crates/app/src/app_tests.rs | author: watchthelight </wtl>
//! Tests of [`App`] with a host that has no folders and no window.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use orca_engine::Refusal;
use tokio::runtime::Handle;

use crate::startup::Stage;
use crate::tray::{Facts, Toggle, lines};
use crate::{App, CloseAction, Config, Event, Host};

/// A host with no folders, that remembers how it was asked to end.
#[derive(Debug, Default)]
struct Quiet {
    exits: Mutex<Vec<i32>>,
}

impl Host for Quiet {
    fn data_dir(&self) -> Option<PathBuf> {
        None
    }

    fn resource_dir(&self) -> Option<PathBuf> {
        None
    }

    fn exit(&self, code: i32) {
        self.exits.lock().unwrap_or_else(PoisonError::into_inner).push(code);
    }
}

fn app() -> (App, Arc<Quiet>) {
    let host = Arc::new(Quiet::default());
    let config = Config { launched: Instant::now(), quiet_accounts: true };
    (App::new(Arc::clone(&host) as Arc<dyn Host>, Handle::current(), config), host)
}

#[tokio::test]
async fn phone_controls_require_an_active_pod() {
    let (app, _) = app();
    assert!(app.webcontrol_start(crate::webcontrol::Mode::Local).await.is_err());
    assert!(app.webcontrol_opened().await.is_none());
}

#[tokio::test]
async fn a_link_opened_outside_is_kept_once_and_announced() {
    let (app, _) = app();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    app.on_event(move |event| {
        sink.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event.name().unwrap_or("none").to_owned());
    });
    let mut channel = app.subscribe();
    // The program's own path comes first and is not an argument.
    app.second_start(vec!["orca.exe".into(), "orca://join/K7VX4P".into()]);
    assert_eq!(*seen.lock().unwrap_or_else(PoisonError::into_inner), ["invitation-opened"]);
    assert!(matches!(channel.try_recv(), Ok(Event::InvitationOpened)));
    assert_eq!(app.take_invitation().as_deref(), Some("orca://join/K7VX4P"));
    assert_eq!(app.take_invitation(), None);
    // Nothing that is no link is announced or kept.
    app.second_start(vec!["orca.exe".into(), "--flag".into()]);
    assert_eq!(seen.lock().unwrap_or_else(PoisonError::into_inner).len(), 1);
    assert_eq!(app.take_invitation(), None);
}

#[tokio::test]
async fn a_window_in_no_pod_closes_and_quitting_ends_the_program() {
    let (app, host) = app();
    assert_eq!(app.close_requested(), CloseAction::Close);
    assert!(!app.in_pod());
    app.quit_from_tray();
    assert_eq!(*host.exits.lock().unwrap_or_else(PoisonError::into_inner), [0]);
}

#[tokio::test]
async fn startup_news_goes_out_once_per_change() {
    let (app, _) = app();
    let mut channel = app.subscribe();
    app.advance(Stage::Shell);
    app.advance(Stage::Shell);
    let Ok(Event::StartupProgress(snapshot)) = channel.try_recv() else {
        panic!("the first completion is news");
    };
    assert_eq!(
        serde_json::to_value(&*snapshot).ok(),
        serde_json::to_value(app.startup_state()).ok()
    );
    assert!(channel.try_recv().is_err(), "the second completion changed nothing");
}

#[tokio::test]
async fn the_tray_hears_a_change_once_and_only_from_the_pod_that_counts() {
    let (app, _) = app();
    let mut channel = app.subscribe();
    let shown = lines(&Facts::playing_for_test());
    let bus = app.bus();
    let first = bus.tray_begin();
    let second = bus.tray_begin();
    // The first Pod is gone as soon as the second began: its report is dropped.
    bus.tray_show(first, shown.clone());
    assert!(channel.try_recv().is_err());
    bus.tray_show(second, shown.clone());
    bus.tray_show(second, shown);
    assert!(matches!(channel.try_recv(), Ok(Event::Tray(Some(_)))));
    assert!(channel.try_recv().is_err(), "the same lines are not sent twice");
    assert_eq!(app.tray_lines().map(|lines| lines.toggle), Some(Toggle::Pause));
    bus.tray_end(second);
    assert!(matches!(channel.try_recv(), Ok(Event::Tray(None))));
    assert_eq!(app.tray_lines(), None);
}

#[test]
fn the_page_events_have_the_names_and_payloads_the_page_reads() {
    for (event, name) in [
        (Event::LeaveAsked, "leave-asked"),
        (Event::QuitAsked, "quit-asked"),
        (Event::CloseAsked, "close-asked"),
        (Event::InvitationOpened, "invitation-opened"),
    ] {
        assert_eq!(event.name(), Some(name));
        assert_eq!(event.json().as_deref(), Some("null"));
    }
    let refused = Event::PodRefused(Refusal::Over);
    assert_eq!(refused.name(), Some("pod-refused"));
    assert_eq!(refused.json(), serde_json::to_string(&Refusal::Over).ok());
    assert_eq!(Event::Tray(None).name(), None);
    assert_eq!(Event::Tray(None).json(), None);
}
