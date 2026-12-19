// <wtl> project: orca | file: apps/native/src/lyrics.rs | author: watchthelight </wtl>
//! The lyrics panel in the window (docs/decisions/0029-synced-lyrics-from-lrclib.md): what the
//! shell library knows of the track's lyrics, the Pod's position, and the memory a movement
//! needs: which line was lit before this one and since when, and where the list was last put.
//!
//! The lyrics themselves are looked up by `orca_app::lyrics` and only while the switch is on;
//! this file draws and never sends anything. The list moves by the lyrics panel's own
//! arithmetic (`duration::MOVE` on the standard curve), one `ScrollTo` a frame while it moves.

use std::sync::Arc;
use std::time::{Duration, Instant};

use orca_app::App;
use orca_app::lyrics::{Lines, Shown};
use orca_interface::controls::Ui;
use orca_interface::motion::{WAIT_MS, duration};
use orca_interface::pod::PodView;
use orca_interface::screens::pod::lyrics::{LIST, Lyrics, Plan, Show, lyrics, viewport, width};
use orca_interface::screens::pod::words::position_after;
use orca_ui::anim::key;
use orca_ui::tree::Node;
use orca_ui::window::Command;

/// What the window remembers of the lyrics between frames.
#[derive(Debug)]
pub struct Follow {
    /// The lines broken into rows, for this set of words and width.
    plan: Option<(Arc<Lines>, u32, Plan)>,
    current: Option<usize>,
    previous: Option<usize>,
    /// When `current` became the current line.
    since: Instant,
    /// When the wait for an answer began.
    waiting: Option<Instant>,
    /// Where the list was last put, so a frame with nothing new says nothing.
    put: Option<f32>,
}

impl Default for Follow {
    fn default() -> Self {
        Self {
            plan: None,
            current: None,
            previous: None,
            since: Instant::now(),
            waiting: None,
            put: None,
        }
    }
}

impl Follow {
    /// The panel for this frame. `elapsed_ms` is how long ago the Pod's view arrived, so the
    /// words follow this listener's music when Discord Sync delays it.
    pub fn panel(
        &mut self,
        ui: &mut Ui,
        core: &App,
        view: &PodView,
        elapsed_ms: u64,
        out: &mut Vec<Command>,
    ) -> Node {
        let update = core.lyrics_state();
        let now = Instant::now();
        if !matches!(update.shown, Shown::Loading) {
            self.waiting = None;
        } else if self.waiting.is_none() {
            self.waiting = Some(now);
        }
        let delay = if view.player.follow == "independent" { 0 } else { view.voice_delay_ms };
        let position =
            u32::try_from(position_after(view, elapsed_ms).saturating_sub(u64::from(delay)))
                .unwrap_or(u32::MAX);
        let reduced = ui.frame.tweens.reduced;
        let show = match &update.shown {
            Shown::Off => Show::Off,
            Shown::Idle => Show::Idle,
            Shown::Loading => Show::Loading {
                waited: self.waiting.is_some_and(|since| {
                    now.saturating_duration_since(since) >= Duration::from_millis(WAIT_MS.into())
                }),
            },
            Shown::NotFound => Show::NotFound,
            Shown::Found { lines } => {
                let wide = width(ui);
                let kept = self
                    .plan
                    .as_ref()
                    .is_some_and(|(key, at, _)| Arc::ptr_eq(key, lines) && *at == wide.to_bits());
                if !kept {
                    self.closed();
                    self.plan =
                        Some((Arc::clone(lines), wide.to_bits(), Plan::new(ui, lines, wide)));
                }
                match &self.plan {
                    Some((_, _, plan)) => Show::Found(plan),
                    None => Show::NotFound,
                }
            }
        };
        let current = match show {
            Show::Found(plan) => plan.current(position),
            _ => None,
        };
        if current != self.current {
            self.previous = self.current;
            self.current = current;
            self.since = now;
        }
        let since_ms = u32::try_from(now.saturating_duration_since(self.since).as_millis())
            .unwrap_or(u32::MAX);
        let panel = Lyrics {
            show,
            position_ms: position,
            previous: self.previous,
            since_ms,
            reduced_motion: reduced,
        };
        // The list is put where the move has got to; between moves it stays where the listener
        // left it, and a scroll by hand holds until the next line.
        if matches!(show, Show::Found(_)) {
            let at = panel.scroll(viewport(ui));
            if self.put != Some(at) {
                out.push(Command::ScrollTo(key(LIST), at));
                self.put = Some(at);
            }
        } else {
            self.put = None;
        }
        lyrics(ui, &panel)
    }

    /// When the panel next has to be drawn though nothing else changed: while a line is
    /// moving into place, and when a wait is long enough to be said.
    pub fn wake(&self, now: Instant) -> Option<Instant> {
        let moving = Duration::from_millis(u64::from(duration::MOVE));
        if self.current.is_some() && now.saturating_duration_since(self.since) < moving {
            return Some(now + Duration::from_millis(8));
        }
        self.waiting
            .map(|since| since + Duration::from_millis(WAIT_MS.into()))
            .filter(|at| *at > now)
    }

    /// The window's own list place is the shell's again: the next panel puts it afresh.
    pub fn closed(&mut self) {
        self.plan = None;
        self.put = None;
        self.current = None;
        self.previous = None;
    }
}
