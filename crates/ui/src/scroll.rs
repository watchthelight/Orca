// <wtl> project: orca | file: crates/ui/src/scroll.rs | author: watchthelight </wtl>
//! How a region scrolls, as Chromium scrolls it on Windows: the distance of a wheel notch or a
//! key, and the animation that carries the offset there. The numbers are Chromium's, read from
//! its source on 2026-12-16 (chromium.googlesource.com, branch main):
//!
//! - A wheel notch is `WHEEL_DELTA` (120) of Windows' delta. Chromium divides that out to ticks,
//!   multiplies by `SPI_GETWHEELSCROLLLINES` (3 by default) and by `100 / 3` pixels a line, so
//!   a notch at the default setting is 100 pixels. When the setting is `WHEEL_PAGESCROLL` a
//!   notch is a page. (ui/events/blink/web_input_event_builders_win.cc,
//!   `WebMouseWheelEventBuilder::Build`, `kScrollbarPixelsPerLine`.)
//! - A line step of the keyboard is 40 pixels, a page step is 0.875 of the view (the overlap
//!   cap is `INT_MAX` outside macOS, so the fraction wins), at least 1.
//!   (cc/input/scroll_utils.h `kPixelsPerLineStep`, `kMinFractionToStepWhenPaging`,
//!   `kMaxOverlapBetweenPages`; scroll_utils.cc `CalculatePageStep`.)
//! - A wheel scroll animates along `cubic-bezier(0.42, 0, 0.58, 1)` for as many sixtieths of a
//!   second as `14 - |delta| / 60` says, kept between 6 and 12 (so 200 ms for 120 pixels or
//!   less, 100 ms for 480 or more). A key scroll takes 9 sixtieths (150 ms).
//!   (cc/animation/scroll_offset_animation_curve.cc: `kConstantDuration`, `kDurationDivisor`,
//!   `kInverseDelta*`, `kEaseInOutControlPoints`; scroll_offset_animation_curve_factory.cc
//!   chooses `kInverseDelta` for the wheel and `kConstant` for the keyboard.)
//! - A scroll that arrives while one runs does not start over: the curve is retargeted
//!   (`UpdateTarget`) from where it stands, keeps its speed, and takes the shorter of its
//!   duration and the time the old speed would need.
//! - A touchpad's pixel deltas (`kScrollByPrecisePixel`) and a listener who turned animation
//!   effects off scroll at once. (third_party/blink/renderer/core/scroll/scroll_animator.cc,
//!   `UserScroll`; ui/gfx/animation/animation_win.cc, `ScrollAnimationsEnabledBySystem` is
//!   `ShouldRenderRichAnimation`, that is `SPI_GETCLIENTAREAANIMATION`.)

use std::collections::HashMap;
use std::time::Instant;

use crate::anim::Key;

/// Pixels of a wheel notch at Windows' default of three lines.
pub const NOTCH: f32 = 100.0;
/// Pixels of one line at the setting's lines: 100 / 3.
const LINE: f32 = 100.0 / 3.0;
/// The keyboard's line step.
pub const LINE_STEP: f32 = 40.0;

/// The pixels of one wheel notch for `lines` of Windows' setting; `None` means a page
/// (`WHEEL_PAGESCROLL`).
pub fn notch(lines: Option<u32>) -> Option<f32> {
    lines.map(|lines| lines as f32 * LINE)
}

/// The keyboard's page step for a view this tall.
pub fn page_step(view: f32) -> f32 {
    ((view * 0.875).floor()).max(1.0)
}

/// How near an edge of a list the pointer carries the list along while a row is held, in
/// pixels (`pod/Queue.svelte`, `EDGE`).
pub const EDGE: f32 = 36.0;
/// The fastest the list moves along under a held row, in pixels a second (`EDGE_SPEED`).
pub const EDGE_SPEED: f32 = 720.0;
/// The longest step of time one frame of that movement counts, in seconds (`Math.min(.., 50)`).
pub const EDGE_STEP: f64 = 0.05;

/// How fast a list whose box spans `top` to `bottom` moves along under a held row while the
/// pointer is at `y`, in pixels a second, up (negative) or down: nothing farther than `EDGE`
/// from an edge, and more the nearer the pointer is to it or the farther beyond it, up to
/// `EDGE_SPEED` (`pod/Queue.svelte`, the frame step of a carry).
pub fn edge_speed(top: f32, bottom: f32, y: f32) -> f32 {
    let into = (top + EDGE - y).max(y - (bottom - EDGE));
    if into <= 0.0 {
        return 0.0;
    }
    let way = if y < top + EDGE { -1.0 } else { 1.0 };
    way * EDGE_SPEED * (into / EDGE).min(1.0)
}

/// How far a region scrolls to show a control that has the focus, as a browser does for a
/// focus that came from the keyboard (`ScrollAlignment::CenterIfNeeded`): not at all when the
/// control is in view, to the nearer edge when it is partly in view, and to the middle when it
/// is out of view. `top` and `bottom` are the control's, `view_top` and `view_bottom` the
/// region's, in the same pixels; the answer is the change of offset, positive going down.
pub fn reveal_delta(top: f32, bottom: f32, view_top: f32, view_bottom: f32) -> f32 {
    if top >= view_top && bottom <= view_bottom {
        0.0
    } else if bottom <= view_top || top >= view_bottom {
        (top + bottom) / 2.0 - (view_top + view_bottom) / 2.0
    } else if top < view_top {
        top - view_top
    } else {
        bottom - view_bottom
    }
}

/// How a scroll was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// A wheel notch: animated, longer for short distances.
    Wheel,
    /// A key: animated, 150 ms.
    Keyboard,
    /// A touchpad's pixels: at once.
    Precise,
}

/// A cubic Bezier timing function, as Chromium's `CubicBezierTimingFunction`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bezier {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

/// `kEaseInOutControlPoints`.
const EASE_IN_OUT: Bezier = Bezier { x1: 0.42, y1: 0.0, x2: 0.58, y2: 1.0 };

impl Bezier {
    fn at(a: f64, b: f64, s: f64) -> f64 {
        3.0 * (1.0 - s) * (1.0 - s) * s * a + 3.0 * (1.0 - s) * s * s * b + s * s * s
    }

    fn solve(&self, x: f64) -> f64 {
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        for _ in 0..48 {
            let mid = (lo + hi) / 2.0;
            if Self::at(self.x1, self.x2, mid) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo + hi) / 2.0
    }

    /// The progress at this share of the time.
    pub fn value(&self, x: f64) -> f64 {
        let x = x.clamp(0.0, 1.0);
        Self::at(self.y1, self.y2, self.solve(x))
    }

    /// How fast the progress changes at this share of the time (`Slope`).
    pub fn slope(&self, x: f64) -> f64 {
        let s = self.solve(x.clamp(0.0, 1.0));
        let d = |a: f64, b: f64| {
            3.0 * (1.0 - s) * (1.0 - s) * a
                + 6.0 * (1.0 - s) * s * (b - a)
                + 3.0 * s * s * (1.0 - b)
        };
        let dx = d(self.x1, self.x2);
        if dx.abs() < 1e-9 { 0.0 } else { d(self.y1, self.y2) / dx }
    }
}

/// `kEpsilon` of the curve.
const EPSILON: f64 = 0.01;

/// One scroll animation, in seconds from its start (`cc::ScrollOffsetAnimationCurve`).
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    initial: f64,
    target: f64,
    /// When the segment now running ends, in seconds from the start.
    total: f64,
    last_retarget: f64,
    bezier: Bezier,
    how: How,
}

impl Curve {
    /// A curve from where the offset is to where it goes, for a wheel or a key.
    pub fn new(initial: f32, target: f32, how: How) -> Self {
        let mut curve = Self {
            initial: f64::from(initial),
            target: f64::from(target),
            total: 0.0,
            last_retarget: 0.0,
            bezier: EASE_IN_OUT,
            how,
        };
        curve.total = curve.segment(curve.target - curve.initial);
        curve
    }

    /// `EaseInOutSegmentDuration`: seconds.
    fn segment(&self, delta: f64) -> f64 {
        let frames = match self.how {
            How::Keyboard | How::Precise => 9.0,
            How::Wheel => {
                // kInverseDeltaOffset + |delta| * kInverseDeltaSlope, kept in 6..=12 frames.
                let slope = (6.0 - 12.0) / (480.0 - 120.0);
                let offset = 12.0 - 120.0 * slope;
                (offset + delta.abs() * slope).clamp(6.0, 12.0)
            }
        };
        frames / 60.0
    }

    pub fn target(&self) -> f32 {
        self.target as f32
    }

    /// Where the offset is `t` seconds in.
    pub fn value(&self, t: f64) -> f32 {
        let duration = self.total - self.last_retarget;
        let t = t - self.last_retarget;
        if duration == 0.0 || t >= duration {
            return self.target as f32;
        }
        if t <= 0.0 {
            return self.initial as f32;
        }
        let progress = self.bezier.value(t / duration);
        (self.initial + (self.target - self.initial) * progress) as f32
    }

    /// Whether the curve has reached its target by `t`.
    pub fn done(&self, t: f64) -> bool {
        t >= self.total
    }

    /// Pixels a second at `t` (`CalculateVelocity`).
    fn velocity(&self, t: f64) -> f64 {
        let duration = self.total - self.last_retarget;
        if duration <= 0.0 {
            return 0.0;
        }
        let slope = self.bezier.slope((t - self.last_retarget) / duration);
        slope * ((self.target - self.initial) / duration)
    }

    /// `UpdateTarget`: a scroll that arrives while the curve runs.
    pub fn update_target(&mut self, t: f64, new_target: f32) {
        let new_target = f64::from(new_target);
        let t = t.max(self.last_retarget);
        if (self.target - new_target).abs() < EPSILON {
            self.target = new_target;
            return;
        }
        let here = f64::from(self.value(t));
        let new_delta = new_target - here;
        if new_delta.abs() < EPSILON {
            self.last_retarget = t;
            self.total = t;
            self.target = new_target;
            return;
        }
        let old_duration = self.total - self.last_retarget;
        if old_duration == 0.0 {
            self.total = self.segment(new_delta);
            self.target = new_target;
            return;
        }
        // The shorter of the segment's own time and what the speed now would need
        // (`VelocityBasedDurationBound`, with its fudge of 2.5 for the ease out).
        let velocity = self.velocity(t);
        let bound = if velocity.abs() < EPSILON {
            f64::INFINITY
        } else {
            let bound = new_delta / velocity * 2.5;
            if bound < 0.0 { f64::INFINITY } else { bound }
        };
        let new_duration = self.segment(new_delta).min(bound);
        if new_duration < EPSILON {
            self.target = new_target;
            self.total = t;
            return;
        }
        // The new segment keeps the speed of the old one: the first control point's height
        // is scaled by the slope (`EaseInOutWithInitialSlope`, slope clamped to 1000).
        let slope = (velocity * (new_duration / new_delta)).clamp(-1000.0, 1000.0);
        self.bezier = Bezier {
            x1: EASE_IN_OUT.x1,
            y1: EASE_IN_OUT.x1 * slope,
            x2: EASE_IN_OUT.x2,
            y2: EASE_IN_OUT.y2,
        };
        self.initial = here;
        self.target = new_target;
        self.total = t + new_duration;
        self.last_retarget = t;
    }
}

#[derive(Debug)]
struct Region {
    offset: f32,
    run: Option<(Curve, Instant)>,
}

impl Region {
    fn position(&self, now: Instant, reduced: bool) -> f32 {
        match &self.run {
            Some((curve, _)) if reduced => curve.target(),
            Some((curve, start)) => {
                curve.value(now.saturating_duration_since(*start).as_secs_f64())
            }
            None => self.offset,
        }
    }
}

/// The place of every scrolling region of a window, by the region's key. The window keeps it
/// from one frame to the next, so a screen that is built again keeps its scroll.
#[derive(Debug, Default)]
pub struct Scrolls {
    regions: HashMap<Key, Region>,
    now: Option<Instant>,
    moving: bool,
    changed: bool,
    /// Whoever turned animation effects off is scrolled at once.
    pub reduced: bool,
}

impl Scrolls {
    /// Begins a frame at this moment.
    pub fn begin(&mut self, now: Instant) {
        self.now = Some(now);
        self.moving = false;
        self.changed = false;
    }

    /// Whether a region seen in this frame is still on its way: another frame is needed.
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// Where this frame will draw a virtual list, before layout can clamp it.
    pub(crate) fn preview(&self, key: Key) -> f32 {
        let Some(region) = self.regions.get(&key) else { return 0.0 };
        self.now.map_or(region.offset, |now| region.position(now, self.reduced))
    }

    /// The offset of a region in this frame, whose content can be scrolled `max` pixels.
    pub fn frame(&mut self, key: Key, max: f32, now: Instant) -> f32 {
        let region = self.regions.entry(key).or_insert(Region { offset: 0.0, run: None });
        let was = region.offset;
        region.offset = region.position(now, self.reduced);
        if let Some((curve, start)) = &region.run {
            let t = now.saturating_duration_since(*start).as_secs_f64();
            if self.reduced || curve.done(t) {
                region.run = None;
            } else {
                self.moving = true;
            }
        }
        let clamped = region.offset.clamp(0.0, max.max(0.0));
        if clamped != region.offset {
            region.offset = clamped;
            // The content shrank under the animation: it ends where the content ends.
            region.run = None;
        } else if region.run.as_ref().is_some_and(|(curve, _)| curve.target() > max.max(0.0)) {
            region.run = None;
        }
        self.changed |= region.offset != was;
        region.offset
    }

    /// Whether a region seen in this frame needs another: a list that is carried along under a
    /// held row moves without a curve that says so.
    pub fn keep_moving(&mut self) {
        self.moving = true;
    }

    /// Whether any region stands elsewhere than it did when the last frame began.
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// Where a region is going: its target while it runs, else where it stands.
    pub fn target(&self, key: Key) -> f32 {
        self.regions.get(&key).map_or(0.0, |region| {
            region.run.as_ref().map_or(region.offset, |(curve, _)| curve.target())
        })
    }

    /// Every region that is scrolled away from its top, with where it is going.
    pub fn scrolled(&self) -> Vec<(Key, f32)> {
        let mut out: Vec<(Key, f32)> = self
            .regions
            .keys()
            .map(|key| (*key, self.target(*key)))
            .filter(|(_, at)| *at > 0.0)
            .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    }

    /// Where a region stands now.
    pub fn offset(&self, key: Key) -> f32 {
        self.regions.get(&key).map_or(0.0, |region| region.offset)
    }

    /// Moves a region by `delta` pixels from where it is going.
    pub fn by(&mut self, key: Key, delta: f32, how: How, max: f32, now: Instant) {
        let to = self.target(key) + delta;
        self.to(key, to, how, max, now);
    }

    /// Sends a region to an offset, kept inside `0..=max`.
    pub fn to(&mut self, key: Key, target: f32, how: How, max: f32, now: Instant) {
        let target = target.clamp(0.0, max.max(0.0));
        let reduced = self.reduced;
        let region = self.regions.entry(key).or_insert(Region { offset: 0.0, run: None });
        if reduced || how == How::Precise {
            self.changed |= region.offset != target;
            region.offset = target;
            region.run = None;
            return;
        }
        match &mut region.run {
            Some((curve, start)) => {
                let t = now.saturating_duration_since(*start).as_secs_f64();
                curve.update_target(t, target);
            }
            None => {
                if (target - region.offset).abs() >= EPSILON as f32 {
                    region.run = Some((Curve::new(region.offset, target, how), now));
                }
            }
        }
        self.moving = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_notch_is_100_pixels() {
        assert!((notch(Some(3)).unwrap_or(0.0) - NOTCH).abs() < 1e-3);
        assert_eq!(notch(None), None);
    }

    #[test]
    fn a_page_is_seven_eighths_of_the_view() {
        assert_eq!(page_step(600.0), 525.0);
        assert_eq!(page_step(0.5), 1.0);
    }

    #[test]
    fn a_wheel_curve_takes_200_ms_for_a_short_way_and_100_for_a_long_one() {
        let short = Curve::new(0.0, 100.0, How::Wheel);
        assert!(!short.done(0.199) && short.done(0.2001));
        let long = Curve::new(0.0, 600.0, How::Wheel);
        assert!(!long.done(0.099) && long.done(0.1001));
        // At 300 pixels the frames are 14 - 5 = 9: 150 ms.
        let middle = Curve::new(0.0, 300.0, How::Wheel);
        assert!(!middle.done(0.149) && middle.done(0.1501));
    }

    #[test]
    fn a_key_curve_takes_150_ms() {
        let keys = Curve::new(0.0, 40.0, How::Keyboard);
        assert!(!keys.done(0.149) && keys.done(0.1501));
    }

    #[test]
    fn the_curve_starts_and_ends_where_it_is_told_and_is_even_about_the_middle() {
        let curve = Curve::new(10.0, 110.0, How::Wheel);
        assert_eq!(curve.value(0.0), 10.0);
        assert_eq!(curve.value(0.3), 110.0);
        assert!((curve.value(0.1) - 60.0).abs() < 0.5);
        // Ease in out: slower at the start than at the middle.
        assert!(curve.value(0.02) - 10.0 < 5.0);
    }

    #[test]
    fn a_second_notch_retargets_without_a_jump() {
        let mut curve = Curve::new(0.0, 100.0, How::Wheel);
        let before = curve.value(0.1);
        curve.update_target(0.1, 200.0);
        assert!((curve.value(0.1) - before).abs() < 0.01);
        assert_eq!(curve.value(1.0), 200.0);
        assert!(!curve.done(0.1));
    }

    #[test]
    fn virtual_rows_follow_the_current_frame_even_on_a_long_keyboard_scroll() {
        let mut scrolls = Scrolls::default();
        let start = Instant::now();
        scrolls.to(1, 560_000.0, How::Keyboard, 560_000.0, start);
        for ms in [0, 16, 75, 125, 150] {
            let now = start + std::time::Duration::from_millis(ms);
            scrolls.begin(now);
            let at = scrolls.preview(1);
            assert_eq!(at, scrolls.frame(1, 560_000.0, now));
        }
        assert_eq!(scrolls.offset(1), 560_000.0);
    }

    #[test]
    fn scrolls_clamp_and_reach_the_target() {
        let mut scrolls = Scrolls::default();
        let start = Instant::now();
        scrolls.begin(start);
        scrolls.by(1, 500.0, How::Wheel, 300.0, start);
        assert_eq!(scrolls.target(1), 300.0);
        assert!(scrolls.moving());
        let later = start + std::time::Duration::from_millis(500);
        scrolls.begin(later);
        assert_eq!(scrolls.frame(1, 300.0, later), 300.0);
        assert!(!scrolls.moving());
        scrolls.by(1, -1000.0, How::Precise, 300.0, later);
        assert_eq!(scrolls.frame(1, 300.0, later), 0.0);
    }

    #[test]
    fn a_held_row_scrolls_the_list_only_near_an_edge_and_faster_the_nearer() {
        // A list from 100 to 500.
        assert_eq!(edge_speed(100.0, 500.0, 300.0), 0.0);
        assert_eq!(edge_speed(100.0, 500.0, 136.0), 0.0);
        assert_eq!(edge_speed(100.0, 500.0, 464.0), 0.0);
        // Halfway into the zone: half the speed, up at the top and down at the bottom.
        assert_eq!(edge_speed(100.0, 500.0, 118.0), -EDGE_SPEED / 2.0);
        assert_eq!(edge_speed(100.0, 500.0, 482.0), EDGE_SPEED / 2.0);
        // At the edge and beyond it: the full speed, and no more.
        assert_eq!(edge_speed(100.0, 500.0, 100.0), -EDGE_SPEED);
        assert_eq!(edge_speed(100.0, 500.0, 20.0), -EDGE_SPEED);
        assert_eq!(edge_speed(100.0, 500.0, 900.0), EDGE_SPEED);
    }

    #[test]
    fn focus_scrolls_a_control_into_view_as_a_browser_does() {
        // In view: nothing. Partly above: its top to the edge. Partly below: its bottom to the
        // edge. Out of view: its middle to the middle.
        assert_eq!(reveal_delta(110.0, 166.0, 100.0, 500.0), 0.0);
        assert_eq!(reveal_delta(80.0, 136.0, 100.0, 500.0), -20.0);
        assert_eq!(reveal_delta(470.0, 526.0, 100.0, 500.0), 26.0);
        assert_eq!(reveal_delta(900.0, 956.0, 100.0, 500.0), 628.0);
        assert_eq!(reveal_delta(-300.0, -244.0, 100.0, 500.0), -572.0);
    }

    #[test]
    fn a_step_of_a_carry_counts_at_most_fifty_milliseconds() {
        let step = f64::from(EDGE_SPEED) * (0.2_f64).min(EDGE_STEP);
        assert_eq!(step, 36.0);
    }

    #[test]
    fn reducing_motion_midway_finishes_the_scroll_without_another_frame() {
        let mut scrolls = Scrolls::default();
        let now = Instant::now();
        scrolls.by(7, 100.0, How::Wheel, 1000.0, now);
        let midway = now + std::time::Duration::from_millis(40);
        scrolls.begin(midway);
        assert!((0.0..100.0).contains(&scrolls.frame(7, 1000.0, midway)));
        assert!(scrolls.moving());
        scrolls.reduced = true;
        scrolls.begin(midway);
        assert_eq!(scrolls.frame(7, 1000.0, midway), 100.0);
        assert!(!scrolls.moving());
        scrolls.reduced = false;
        assert_eq!(scrolls.frame(7, 1000.0, midway), 100.0);
    }

    #[test]
    fn reduced_motion_scrolls_at_once() {
        let mut scrolls = Scrolls { reduced: true, ..Scrolls::default() };
        let now = Instant::now();
        scrolls.begin(now);
        scrolls.by(7, 100.0, How::Wheel, 1000.0, now);
        assert_eq!(scrolls.frame(7, 1000.0, now), 100.0);
    }

    #[test]
    fn content_that_shrinks_pulls_the_offset_back() {
        let mut scrolls = Scrolls::default();
        let now = Instant::now();
        scrolls.by(2, 400.0, How::Precise, 400.0, now);
        assert_eq!(scrolls.frame(2, 400.0, now), 400.0);
        assert_eq!(scrolls.frame(2, 150.0, now), 150.0);
    }
}
