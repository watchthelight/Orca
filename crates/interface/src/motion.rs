// <wtl> project: orca | file: crates/interface/src/motion.rs | author: watchthelight </wtl>
//! Orca's motion, in one place: `apps/desktop/src/lib/motion.ts` and the curve of
//! `lib/enter.ts` in Rust. docs/design/motion.md says where each value comes from and when
//! to use it. `tests/motion.rs` holds the numbers to the style sheet's and the curves to the
//! TypeScript's.
//!
//! Motion here explains a change: where something came from, where it went, what caused it.
//! Exits are shorter than entrances, nothing overshoots, and nothing waits for an animation
//! before it takes the next input.

/// Durations in milliseconds, by what moves.
pub mod duration {
    /// Hover, press, focus: the answer to a pointer or a key.
    pub const PRESS: u32 = 100;
    /// A control changing state: a switch, a selection, a row's actions showing.
    pub const STATE: u32 = 150;
    /// Something arriving on the screen.
    pub const ENTER: u32 = 220;
    /// Something leaving. About two thirds of an arrival.
    pub const EXIT: u32 = 150;
    /// A menu or popover opening, and closing.
    pub const MENU_IN: u32 = 167;
    pub const MENU_OUT: u32 = 83;
    /// A screen arriving over the one it replaces.
    pub const SCREEN: u32 = 200;
    /// The screen that is replaced, going while the next arrives over it.
    pub const SCREEN_OUT: u32 = 140;
    /// How long the arriving screen holds back, so the two are on top of each other only
    /// briefly.
    pub const SCREEN_LAG: u32 = 50;
    /// Rows moving to new places: a reorder, a row made room for, an insert.
    pub const MOVE: u32 = 240;
    /// A cover taking the place of another, on the stage and behind it.
    pub const ART: u32 = 400;
    /// How long a success stays still on screen before it goes.
    pub const HOLD: u32 = 900;
    /// The sky's colours easing after the sun.
    pub const SKY: u32 = 2000;
}

/// How long a change may wait for the host before the screen shows that it is waiting, in
/// milliseconds. An answer that comes sooner, as nearly all do, shows nothing.
pub const WAIT_MS: u32 = 180;

/// The blur that softens two things crossing in one place, in pixels. Small, short and only
/// ever on a small element, never on the window.
pub const SOFT_PX: f64 = 2.0;

/// A cubic Bezier curve from 0,0 to 1,1, as CSS writes one: `cubic-bezier(x1, y1, x2, y2)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Curve {
    pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// How far the movement is at a share of its time, both 0 to 1.
    pub fn at(&self, x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let along = |a: f64, b: f64, t: f64| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // The curve's x rises with t, so the t for this x is found by halving.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..24 {
            let middle = (low + high) / 2.0;
            if along(self.x1, self.x2, middle) < x {
                low = middle;
            } else {
                high = middle;
            }
        }
        along(self.y1, self.y2, (low + high) / 2.0)
    }
}

/// The easing curves.
pub mod ease {
    use super::Curve;

    /// Most movement on the screen: fast start, long soft landing.
    pub const STANDARD: Curve = Curve::new(0.2, 0.0, 0.0, 1.0);
    /// Arrivals: decelerate into place.
    pub const ENTER: Curve = Curve::new(0.0, 0.0, 0.0, 1.0);
    /// Departures: accelerate away.
    pub const EXIT: Curve = Curve::new(0.3, 0.0, 1.0, 1.0);
    /// Light and color in the background, where no edge moves.
    pub const AMBIENT: Curve = Curve::new(0.33, 0.0, 0.67, 1.0);
}

/// A spring with no overshoot, described by how quickly it responds: the seconds it takes to
/// cover most of the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub response: f64,
}

/// Layout moves and the settling of a dropped row.
pub const SPRING_SMOOTH: Spring = Spring { response: 0.42 };

/// Small, quick settles.
pub const SPRING_SNAPPY: Spring = Spring { response: 0.3 };

impl Spring {
    /// Where the spring, critically damped and released from 0, is after `t` seconds, from 0
    /// to 1. It never passes its target, so it cannot bounce.
    pub fn at(&self, t: f64) -> f64 {
        let omega = (2.0 * std::f64::consts::PI) / self.response;
        1.0 - (1.0 + omega * t) * (-omega * t).exp()
    }

    /// How long the spring takes to come within 0.1 percent of its target, in milliseconds.
    pub fn duration_ms(&self) -> u32 {
        let mut t: f64 = 0.0;
        while self.at(t) < 0.999 {
            t += 0.002;
        }
        (t * 1000.0).round() as u32
    }
}

/// A duration, or 0 for a listener who asked Windows for less motion.
pub fn motion_ms(ms: u32, reduced: bool) -> u32 {
    if reduced { 0 } else { ms }
}

/// The four curves as plain functions of 0 to 1, for the window's transitions.
pub mod curve {
    use super::ease;

    pub fn standard(t: f32) -> f32 {
        ease::STANDARD.at(f64::from(t)) as f32
    }
    pub fn enter(t: f32) -> f32 {
        ease::ENTER.at(f64::from(t)) as f32
    }
    pub fn exit(t: f32) -> f32 {
        ease::EXIT.at(f64::from(t)) as f32
    }
    pub fn ambient(t: f32) -> f32 {
        ease::AMBIENT.at(f64::from(t)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::{curve, duration};

    /// The window's glide between the full size and the compact player's takes `--t-move` on
    /// `--ease` (src-tauri/src/compact.rs, GLIDE and `standard`): the window's own copy of the
    /// curve and the interface's agree, and the times are the same.
    #[test]
    fn the_windows_glide_runs_on_the_standard_curve_for_the_move_time() {
        assert_eq!(u128::from(duration::MOVE), orca_ui::glide::GLIDE.as_millis());
        for step in 0..=100 {
            let t = f64::from(step) / 100.0;
            let own = orca_ui::glide::standard(t);
            let here = f64::from(curve::standard(t as f32));
            assert!((own - here).abs() < 2e-3, "at {t}: {own} against {here}");
        }
    }
}
