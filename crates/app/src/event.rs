// <wtl> project: orca | file: crates/app/src/event.rs | author: watchthelight </wtl>
//! What a front end hears from the shell.
//!
//! The WebView page used to receive these as Tauri events by name. They are one enum here. A
//! front end takes them in one of two ways:
//!
//! - [`Bus::on_event`](crate::App::on_event) registers a callback that runs in place on the
//!   thread that raised the event, in order, and never misses one. The WebView shell forwards
//!   each event to its page this way. A native front end can use it to wake its window.
//! - [`Bus::subscribe`](crate::App::subscribe) gives a channel to poll or to await. It is
//!   bounded, so a front end that stops reading loses the oldest events and is told so
//!   (`RecvError::Lagged`). The Pod view and the telemetry are whole states, so a lost one is
//!   made good by the next, and [`App::pod_view`](crate::App::pod_view) reads the current one.

use std::sync::{Arc, Mutex, PoisonError};

use orca_engine::{PodView, Refusal, Telemetry};
use tokio::sync::broadcast;

use crate::startup::Snapshot;
use crate::tray::{Lines, Now};
use crate::update::Progress;

/// How many events a subscriber may fall behind before it loses the oldest.
const BACKLOG: usize = 512;

/// One thing the front end is told. The names are those of the page's events.
#[derive(Debug, Clone)]
pub enum Event {
    /// `pod-view`: the Pod changed.
    PodView(Box<PodView>),
    /// `pod-telemetry`: the inspector's numbers, about once a second.
    PodTelemetry(Box<Telemetry>),
    /// `pod-refused`: the Pod refused a request made on the tray icon.
    PodRefused(Refusal),
    /// `leave-asked`: somebody chose to leave or end the Pod on the tray icon.
    LeaveAsked,
    /// `quit-asked`: somebody chose Quit on the tray icon while in a Pod.
    QuitAsked,
    /// `close-asked`: the window was asked to close during a Pod, the first time in this run.
    CloseAsked,
    /// `invitation-opened`: an `orca:` link was opened outside Orca. Take it with
    /// [`App::take_invitation`](crate::App::take_invitation).
    InvitationOpened,
    /// `update-progress`: how far an install has come.
    UpdateProgress(Progress),
    /// `startup-progress`: startup moved.
    StartupProgress(Box<Snapshot>),
    /// `lyrics`: the lyrics panel has something else to show: the switch moved, the track
    /// changed, or the service answered. Only the native interface listens; the WebView page
    /// has no lyrics (docs/decisions/0029).
    Lyrics(Box<crate::lyrics::Update>),
    /// The tray menu's Pod lines changed. `None` puts the menu for no Pod back. This one is
    /// not a page event.
    Tray(Option<Lines>),
    /// What the Liminal sync shows changed (liminal.rs). Not a page event: read
    /// [`App::liminal_state`](crate::App::liminal_state).
    Liminal,
}

impl Event {
    /// The page's name for the event, or `None` for one the page never heard of.
    pub const fn name(&self) -> Option<&'static str> {
        Some(match self {
            Self::PodView(_) => "pod-view",
            Self::PodTelemetry(_) => "pod-telemetry",
            Self::PodRefused(_) => "pod-refused",
            Self::LeaveAsked => "leave-asked",
            Self::QuitAsked => "quit-asked",
            Self::CloseAsked => "close-asked",
            Self::InvitationOpened => "invitation-opened",
            Self::UpdateProgress(_) => "update-progress",
            Self::StartupProgress(_) => "startup-progress",
            Self::Lyrics(_) => "lyrics",
            Self::Tray(_) | Self::Liminal => return None,
        })
    }

    /// The payload as the JSON the page reads: `null` for an event that carries nothing.
    /// `None` for an event that is not a page event.
    pub fn json(&self) -> Option<String> {
        let text = match self {
            Self::PodView(view) => serde_json::to_string(view),
            Self::PodTelemetry(telemetry) => serde_json::to_string(telemetry),
            Self::PodRefused(refusal) => serde_json::to_string(refusal),
            Self::UpdateProgress(progress) => serde_json::to_string(progress),
            Self::StartupProgress(snapshot) => serde_json::to_string(snapshot),
            Self::Lyrics(update) => serde_json::to_string(update),
            Self::LeaveAsked | Self::QuitAsked | Self::CloseAsked | Self::InvitationOpened => {
                serde_json::to_string(&())
            }
            Self::Tray(_) | Self::Liminal => return None,
        };
        text.ok()
    }
}

type Sink = Arc<dyn Fn(&Event) + Send + Sync>;

/// Where events are raised. Cheap to clone: every copy is the same bus.
#[derive(Clone)]
pub struct Bus(Arc<Inner>);

struct Inner {
    sinks: Mutex<Vec<Sink>>,
    channel: broadcast::Sender<Event>,
    tray: Mutex<Now>,
}

impl std::fmt::Debug for Bus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bus").finish_non_exhaustive()
    }
}

impl Default for Bus {
    fn default() -> Self {
        Self::new()
    }
}

impl Bus {
    pub fn new() -> Self {
        let (channel, _) = broadcast::channel(BACKLOG);
        Self(Arc::new(Inner {
            sinks: Mutex::new(Vec::new()),
            channel,
            tray: Mutex::new(Now::default()),
        }))
    }

    /// Registers a callback for every event from now on.
    pub fn on_event(&self, sink: impl Fn(&Event) + Send + Sync + 'static) {
        self.0.sinks.lock().unwrap_or_else(PoisonError::into_inner).push(Arc::new(sink));
    }

    /// A channel of the events from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.0.channel.subscribe()
    }

    /// Tells every callback and every subscriber.
    pub fn emit(&self, event: Event) {
        let sinks: Vec<Sink> = self.0.sinks.lock().unwrap_or_else(PoisonError::into_inner).clone();
        for sink in &sinks {
            sink(&event);
        }
        // No subscriber is no failure.
        let _ = self.0.channel.send(event);
    }

    /// A Pod starts. Returns its number, which goes with every report about it.
    pub(crate) fn tray_begin(&self) -> u64 {
        let mut now = self.tray();
        now.count += 1;
        now.pod = now.count;
        now.pod
    }

    /// The lines of Pod `number` changed, or it is over (`None`). A report about any other Pod
    /// comes from one that is gone and is dropped. The event goes out under the lock, so two
    /// reports reach the front end in the order they were made.
    pub(crate) fn tray_show(&self, number: u64, lines: Option<Lines>) {
        let mut now = self.tray();
        if now.pod == number && now.lines != lines {
            now.lines.clone_from(&lines);
            self.emit(Event::Tray(lines));
        }
    }

    /// Pod `number` is gone: nothing about it counts from here on.
    pub(crate) fn tray_end(&self, number: u64) {
        let mut now = self.tray();
        if now.pod == number {
            now.pod = 0;
            if now.lines.take().is_some() {
                self.emit(Event::Tray(None));
            }
        }
    }

    /// The lines the tray menu shows now, if it is the menu of a Pod.
    pub fn tray_lines(&self) -> Option<Lines> {
        self.tray().lines.clone()
    }

    fn tray(&self) -> std::sync::MutexGuard<'_, Now> {
        self.0.tray.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
