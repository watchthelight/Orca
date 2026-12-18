// <wtl> project: orca | file: crates/interface/src/controls.rs | author: watchthelight </wtl>
//! How a control answers the pointer and the keyboard (styles/ui.css): its ground eases to the
//! colour for a pointer over it in 100 ms, it gives a little under a press and settles back,
//! and the keyboard's focus is drawn as a 2 pixel outline 2 pixels out, in the foreground.

use orca_ui::anim::{Key, Way, sub};
use orca_ui::sk;
use orca_ui::text::Fonts;
use orca_ui::window::Frame;

use crate::motion::{curve, duration};
use crate::theme::Theme;

/// What a screen is built with: the fonts, the colours and the window's frame.
pub struct Ui<'f, 'a> {
    pub fonts: &'a Fonts,
    pub theme: Theme,
    pub frame: &'f mut Frame<'a>,
}

impl std::fmt::Debug for Ui<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ui").finish_non_exhaustive()
    }
}

/// Where a control stands: how far the pointer is over it and how far it is pressed, each 0
/// to 1 as the transitions run, and whether the keyboard's focus is drawn on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub hover: f32,
    pub press: f32,
    /// The press as the control's scale gives under it (0.97 at the full press).
    pub scale: f32,
    pub focus: bool,
}

/// `color-mix(in srgb, b part, a)`: from `a` toward `b`.
pub fn mix(a: sk::Color4f, b: sk::Color4f, part: f32) -> sk::Color4f {
    let m = |x: f32, y: f32| x + (y - x) * part;
    // Colours with alpha mix premultiplied, as CSS transitions do.
    let alpha = m(a.a, b.a);
    if alpha <= 0.0 {
        return sk::Color4f::new(0.0, 0.0, 0.0, 0.0);
    }
    let p = |x: f32, xa: f32, y: f32, ya: f32| m(x * xa, y * ya) / alpha;
    sk::Color4f::new(p(a.r, a.a, b.r, b.a), p(a.g, a.a, b.g, b.a), p(a.b, a.a, b.b, b.a), alpha)
}

impl Ui<'_, '_> {
    /// The state of the control with this key, its transitions moved on to this frame.
    pub fn state(&mut self, key: Key) -> State {
        self.button_state(key, duration::STATE)
    }

    /// Play settles as quickly as it presses in both player sizes.
    pub(crate) fn play_state(&mut self, key: Key) -> State {
        self.button_state(key, duration::PRESS)
    }

    fn button_state(&mut self, key: Key, release: u32) -> State {
        let held = self.frame.pressed == Some(key);
        let over = self.frame.hovered == Some(key);
        let hover = self.feedback(sub(key, 1), over || held, duration::PRESS);
        let press = self.feedback(sub(key, 2), over && held, duration::PRESS);
        let give = if over && held { duration::PRESS } else { release };
        let scale = 1.0 - 0.03 * self.feedback(sub(key, 3), over && held, give);
        let focus = self.frame.focus_visible && self.frame.focused == Some(key);
        State { hover, press, scale, focus }
    }

    /// Binary CSS transitions shorten a reversal by the distance already covered.
    pub(crate) fn feedback(&mut self, key: Key, on: bool, ms: u32) -> f32 {
        let way = Way { ms: ms as f32, delay_ms: 0.0, curve: curve::standard };
        self.frame.tweens.presence(key, on, way, way)
    }

    /// Whether a box is pointed at or holds the focus in one of its parts (`:hover` and
    /// `:focus-within`): the pointer or the focus is on `key` or on any of the controls `inside`
    /// it, which a pointer on them takes from the box itself.
    pub fn near(&self, key: Key, inside: &[Key]) -> bool {
        let frame = &*self.frame;
        let on = |at: Option<Key>| at.is_some_and(|at| at == key || inside.contains(&at));
        on(frame.hovered) || on(frame.pressed) || on(frame.focused)
    }

    /// The focus mark of a control, if the keyboard put the focus there.
    pub fn focus_ring(&self, state: State) -> Option<(f32, f32, sk::Color4f)> {
        state.focus.then_some((2.0, 2.0, self.theme.fg))
    }
}
