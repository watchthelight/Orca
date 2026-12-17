// <wtl> project: orca | file: apps/native/src/more_focus.rs | author: watchthelight </wtl>
//! Where the focus and the scroll go in Settings, as Settings.svelte and App.svelte have them:
//! the arrow keys along the list of categories, each category's own scroll kept while the others
//! are looked at, a page in place of a category that takes the focus on its heading and gives
//! it back to what opened it, closing Settings that puts the focus and the scroll back where
//! they were, and the desktop shortcut read again when the window gets the focus.

use std::time::{Duration, Instant};

use orca_interface::screens::settings::{self, Pane};
use orca_interface::screens::settings_panes::page_keys;
use orca_ui::anim::{Key, key, sub};
use orca_ui::window::{Command, Frame};
use winit::keyboard::{Key as Pressed, NamedKey};

use crate::inbox::Msg;
use crate::shell::Shell;

/// How long a screen that comes back takes before the focus is given back (App.svelte:
/// `setTimeout`, 320 ms; at once with less motion).
const BACK_MS: u64 = 320;

/// The scrolling regions of the screens Settings leaves, by the names of their boxes.
const REGIONS: [&str; 3] = ["settings-pane", "friends", "queue-rows"];

/// What Settings keeps of the focus and the scroll.
#[derive(Clone, Debug, Default)]
pub struct Focusing {
    /// The control last pressed, which is what opened Settings when it opens.
    pub last_pressed: Option<Key>,
    /// Where each region was going as the last frame left it.
    pub seen: Vec<(Key, f32)>,
    /// What had the focus and what was scrolled when Settings opened.
    pub opener: Option<(Key, Scrolls)>,
    /// The focus and the scroll to give back, and when.
    pub restore: Option<Restore>,
    /// How far each category was scrolled when it was left (by its place in the list).
    pub scrolled: [Option<f32>; 7],
    /// How far the category was scrolled when a long text stood in its place, and the control
    /// that opened the page.
    pub inner_from: f32,
    pub inner_opener: Option<Key>,
    /// The window had the focus at the last frame.
    pub was_active: bool,
}

/// A category's place in the list.
type Scrolls = Vec<(Key, f32)>;

/// What is due back, and when.
pub type Restore = (Instant, Key, Scrolls);

fn idx(pane: Pane) -> usize {
    Pane::ALL.iter().position(|each| *each == pane).unwrap_or(0)
}

fn pane_region() -> Key {
    key("settings-pane")
}

impl Shell {
    /// Each frame: where the regions stand, the focus and the scroll that are due back, and the
    /// shortcut read again when the window has come back to the focus.
    pub fn more_frame(&mut self, frame: &mut Frame) {
        let seen = REGIONS.iter().map(|name| (key(name), frame.scroll_of(key(name)).1)).collect();
        self.more.moves.seen = seen;
        if let Some((due, to, scrolls)) = &self.more.moves.restore
            && Instant::now() >= *due
        {
            for (region, offset) in scrolls {
                frame.command(Command::ScrollTo(*region, *offset));
            }
            frame.command(if self.row.pointer {
                Command::FocusQuiet(*to)
            } else {
                Command::Focus(*to)
            });
            self.more.moves.restore = None;
        }
        let active = frame.active;
        let came_back = active && !self.more.moves.was_active;
        self.more.moves.was_active = active;
        if came_back && self.settings_shown() && self.settings_pane == Pane::Updates {
            self.read_shortcut();
        }
    }

    /// The moment the next frame has to be asked for, while the focus waits to be given back.
    pub fn focus_due(&self) -> Option<Instant> {
        self.more.moves.restore.as_ref().map(|(due, _, _)| *due)
    }

    fn settings_shown(&self) -> bool {
        self.pod_settings || self.screen == crate::shell::Screen::Settings
    }

    /// The scroll of the pane, as the last frame left it.
    fn pane_scroll(&self) -> f32 {
        self.more
            .moves
            .seen
            .iter()
            .find(|(region, _)| *region == pane_region())
            .map_or(0.0, |s| s.1)
    }

    /// Settings opens: what had the focus, and how the screen it covers was scrolled.
    pub fn focus_opened(&mut self) {
        let focus = &mut self.more.moves;
        focus.opener = focus.last_pressed.map(|pressed| {
            let scrolls = focus.seen.iter().copied().filter(|(r, _)| *r != pane_region()).collect();
            (pressed, scrolls)
        });
        focus.scrolled = [None; 7];
        focus.restore = None;
    }

    /// Settings closes: the focus and the scroll go back when the screen has come back.
    pub fn focus_closed(&mut self) {
        if let Some((to, scrolls)) = self.more.moves.opener.take() {
            let wait = if self.gaps.reduced { 0 } else { BACK_MS };
            self.more.moves.restore =
                Some((Instant::now() + Duration::from_millis(wait), to, scrolls));
        }
    }

    /// A category chosen: the one left keeps its scroll, the one chosen gets back its own.
    pub fn switch_pane(&mut self, to: Pane, focus: bool) {
        let from = self.settings_pane;
        if to == from && self.more.beyond.inner.is_none() {
            return;
        }
        let at = self.pane_scroll();
        self.more.moves.scrolled[idx(from)] = Some(at);
        self.more_tab(to);
        self.settings_pane = to;
        if to == Pane::Friends {
            self.load_friends();
        }
        if to == Pane::Updates {
            self.read_shortcut();
        }
        let back = self.more.moves.scrolled[idx(to)].unwrap_or(0.0);
        self.out.push(Command::ScrollTo(pane_region(), back));
        if focus {
            self.out.push(Command::Focus(sub(settings::keys::TAB, idx(to) as u64)));
        }
    }

    /// The arrow keys and Home and End along the list of categories, wrapping round.
    pub fn settings_arrow(&mut self, pressed: &Pressed, focused: Option<Key>) -> bool {
        if !self.settings_shown() {
            return false;
        }
        let Some(at) = Pane::ALL
            .iter()
            .position(|pane| Some(sub(settings::keys::TAB, idx(*pane) as u64)) == focused)
        else {
            return false;
        };
        let last = Pane::ALL.len() - 1;
        let to = match pressed {
            Pressed::Named(NamedKey::ArrowDown) => (at + 1) % Pane::ALL.len(),
            Pressed::Named(NamedKey::ArrowUp) => (at + last) % Pane::ALL.len(),
            Pressed::Named(NamedKey::Home) => 0,
            Pressed::Named(NamedKey::End) => last,
            _ => return false,
        };
        self.switch_pane(Pane::ALL[to], true);
        true
    }

    /// A page stands in place of the category: its heading takes the focus, the scroll goes to
    /// the top, and the control that opened it is kept for Back.
    pub fn focus_inner_opened(&mut self, opener: Key, scrolls: bool) {
        self.more.moves.inner_opener = Some(opener);
        if scrolls {
            self.more.moves.inner_from = self.pane_scroll();
            self.out.push(Command::ScrollTo(pane_region(), 0.0));
        }
        self.out.push(if self.row.pointer {
            Command::FocusQuiet(page_keys::HEADING)
        } else {
            Command::Focus(page_keys::HEADING)
        });
    }

    /// Back from the page: the scroll returns (a long text only) and so does the focus.
    pub fn focus_inner_closed(&mut self, scrolls: bool) {
        if scrolls {
            let from = self.more.moves.inner_from;
            self.out.push(Command::ScrollTo(pane_region(), from));
        }
        if let Some(opener) = self.more.moves.inner_opener.take() {
            self.out.push(if self.row.pointer {
                Command::FocusQuiet(opener)
            } else {
                Command::Focus(opener)
            });
        }
    }

    /// Reads the desktop shortcut again, off the window's thread.
    fn read_shortcut(&self) {
        self.spawn(|core, inbox| {
            Box::pin(async move {
                inbox.post(Msg::ShortcutRead(core.desktop_shortcut(None)));
            })
        });
    }
}

#[cfg(test)]
#[path = "more_focus_tests.rs"]
mod tests;
