// <wtl> project: orca | file: crates/ui/src/glide.rs | author: watchthelight </wtl>
//! The window's glide between the full size and the compact player's (src-tauri/src/compact.rs
//! of 2.5.6): it moves from one place and outer size to another over `--t-move`, 240 ms, along
//! the standard curve, `cubic-bezier(0.2, 0, 0, 1)`. 2.5.6 did it in a loop that slept between
//! steps; here the window takes a step with each frame it draws, on the display's beat, so no
//! thread waits and nothing is drawn between beats.

use std::time::{Duration, Instant};

/// How long the window takes from one size to the other: `--t-move` in styles/tokens.css.
pub const GLIDE: Duration = Duration::from_millis(240);

/// A window's outer box in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Box4 {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// A window on its way from one box to another.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    pub from: Box4,
    pub to: Box4,
    pub started: Instant,
}

/// `cubic-bezier(0.2, 0, 0, 1)`, `--ease` in styles/tokens.css, at time `t` from 0 to 1: the
/// function `standard` of 2.5.6's compact.rs.
pub fn standard(t: f64) -> f64 {
    const X1: f64 = 0.2;
    const Y1: f64 = 0.0;
    const X2: f64 = 0.0;
    const Y2: f64 = 1.0;
    let bezier = |p1: f64, p2: f64, s: f64| {
        3.0 * (1.0 - s) * (1.0 - s) * s * p1 + 3.0 * (1.0 - s) * s * s * p2 + s * s * s
    };
    // The curve's own time for `t`, by halving: 30 halvings are finer than any pixel.
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for _ in 0..30 {
        let mid = (low + high) / 2.0;
        if bezier(X1, X2, mid) < t { low = mid } else { high = mid }
    }
    bezier(Y1, Y2, (low + high) / 2.0)
}

impl Glide {
    pub fn new(from: Box4, to: Box4, started: Instant) -> Self {
        Self { from, to, started }
    }

    pub(crate) fn step(&self, now: Instant, reduced: bool) -> (Box4, bool) {
        if reduced { (self.to, true) } else { self.at(now) }
    }

    /// Where the window stands `now`, and whether it has arrived (then it stands on `to`).
    pub fn at(&self, now: Instant) -> (Box4, bool) {
        let t = (now.saturating_duration_since(self.started).as_secs_f64() / GLIDE.as_secs_f64())
            .min(1.0);
        if t >= 1.0 {
            return (self.to, true);
        }
        let k = standard(t);
        let mix = |a: f64, b: f64| a + (b - a) * k;
        let whole = |a: i32, b: i32| mix(f64::from(a), f64::from(b)).round();
        let size = |a: u32, b: u32| mix(f64::from(a), f64::from(b)).round().max(1.0) as u32;
        (
            Box4 {
                x: whole(self.from.x, self.to.x) as i32,
                y: whole(self.from.y, self.to.y) as i32,
                w: size(self.from.w, self.to.w),
                h: size(self.from.h, self.to.h),
            },
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glide_is_240_ms_on_a_curve_that_starts_and_ends_still() {
        assert_eq!(GLIDE, Duration::from_millis(240));
        assert!(standard(0.0).abs() < 1e-6);
        assert!((standard(1.0) - 1.0).abs() < 1e-6);
        let mut before = 0.0;
        for step in 1..=100 {
            let now = standard(f64::from(step) / 100.0);
            assert!(now >= before && now <= 1.0 + 1e-9, "step {step}");
            before = now;
        }
        // Most of the way is done early: the curve decelerates into place.
        assert!(standard(0.5) > 0.8);
    }

    #[test]
    fn it_starts_still_ends_on_the_box_and_never_turns_back() {
        let start = Instant::now();
        let from = Box4 { x: 100, y: 100, w: 1100, h: 740 };
        let to = Box4 { x: 900, y: 600, w: 360, h: 160 };
        let glide = Glide::new(from, to, start);
        assert_eq!(glide.at(start), (from, false));
        let (end, done) = glide.at(start + GLIDE);
        assert_eq!((end, done), (to, true));
        assert!(glide.at(start + GLIDE * 3).1);
        let mut before = 1100;
        for ms in 1..240 {
            let (now, done) = glide.at(start + Duration::from_millis(ms));
            assert!(!done);
            assert!(now.w <= before && now.w >= 360, "{ms} ms");
            before = now.w;
        }
        // Most of the way is done early: the curve decelerates into place.
        let (half, _) = glide.at(start + Duration::from_millis(120));
        assert!(f64::from(1100 - half.w) > 0.8 * 740.0);
    }

    #[test]
    fn reducing_motion_midway_finishes_either_direction() {
        let start = Instant::now();
        let small = Box4 { x: 900, y: 600, w: 360, h: 160 };
        let full = Box4 { x: 100, y: 100, w: 1100, h: 740 };
        for (from, to) in [(small, full), (full, small)] {
            let glide = Glide::new(from, to, start);
            let now = start + GLIDE / 3;
            assert!(!glide.step(now, false).1);
            assert_eq!(glide.step(now, true), (to, true));
        }
    }

    #[test]
    fn a_window_that_grows_back_goes_the_same_way() {
        let start = Instant::now();
        let small = Box4 { x: 900, y: 600, w: 360, h: 160 };
        let full = Box4 { x: 100, y: 100, w: 1100, h: 740 };
        let glide = Glide::new(small, full, start);
        let (quarter, _) = glide.at(start + Duration::from_millis(60));
        assert!(quarter.w > 360 && quarter.w < 1100 && quarter.x < 900);
    }
}
