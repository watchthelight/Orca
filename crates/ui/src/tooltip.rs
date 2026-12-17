// <wtl> project: orca | file: crates/ui/src/tooltip.rs | author: watchthelight </wtl>
//! The tooltip a browser shows for a `title=`. The numbers are Chromium's, read from its source
//! on 2026-12-17 (chromium.googlesource.com, branch main):
//!
//! - It shows 500 ms after the pointer came to rest on something with a title, and goes after
//!   10 seconds (`kDefaultShowTooltipDelay`, `kDefaultHideTooltipDelay` in
//!   ui/views/corewm/tooltip_controller.cc). Moving the pointer on the same title does not
//!   start the wait again, and a tooltip that is showing stays where it came up; only another
//!   title (or none) takes it away and starts a new wait, at the pointer's place then. A press,
//!   a turn of the wheel, a button held while the pointer moves, and leaving the window hide it
//!   (`TooltipController::OnMouseEvent`, `TooltipStateManager`).
//! - It stands 10 pixels right of the pointer and 15 below it (`kCursorOffsetX`,
//!   `kCursorOffsetY`, ui/views/corewm/tooltip.h). One that would pass the right edge is moved
//!   left by as much, and one that would pass the bottom edge stands above the pointer instead
//!   (`TooltipAura::GetTooltipBounds`). The edges are the display's there and the window's here.
//! - Its text has 8 pixels at each side and 4 above and 5 below, inside a border of one pixel,
//!   and is wrapped at 800 pixels (`kBorderInset`, `kTooltipBorderThickness`,
//!   `kTooltipMaxWidth`, ui/views/corewm/tooltip_view_aura.cc and tooltip_aura.cc). The ground
//!   is the primary background at 0xCC alpha and the text and the border the primary
//!   foreground at 0xDE, of the light theme: white and Google gray 900 (ui/color/ui_color_mixer.cc,
//!   `kColorTooltipBackground`, `kColorTooltipForeground`).

use std::time::{Duration, Instant};

use skia_safe as sk;

use crate::text::{Fonts, Style, TOOLTIP};

/// How long the pointer rests on a title before its tooltip shows.
pub const SHOW_AFTER: Duration = Duration::from_millis(500);
/// How long a tooltip stays.
pub const HIDE_AFTER: Duration = Duration::from_secs(10);
/// Where the tooltip stands from the pointer.
pub const OFFSET: (f32, f32) = (10.0, 15.0);
/// The widest a tooltip is before its text wraps.
pub const MAX_WIDTH: f32 = 800.0;
/// The room round the text: left and right, above, below (the border is a part of it).
const INSET: (f32, f32, f32) = (8.0, 4.0, 5.0);

/// What the pointer has done on the titles it passed over.
#[derive(Clone, Debug, Default)]
pub struct Tip {
    /// The text of the title last asked for, whether it shows or not.
    asked: Option<String>,
    anchor: sk::Point,
    /// When the wait ends and the tooltip shows.
    timer: Option<Instant>,
    /// When a tooltip that shows goes.
    until: Option<Instant>,
    visible: bool,
}

impl Tip {
    fn reset(&mut self) {
        self.timer = None;
        self.until = None;
        self.visible = false;
    }

    /// The pointer is at `at` over a box whose title is `under` (none for no title). `held` is
    /// whether a button is down.
    pub fn moved(&mut self, now: Instant, at: sk::Point, under: Option<&str>, held: bool) {
        if held {
            self.reset();
            self.asked = None;
            return;
        }
        // A tooltip that has not come up yet follows the pointer.
        if self.timer.is_some() {
            self.anchor = at;
        }
        let text = under.map(str::trim).filter(|text| !text.is_empty());
        if text == self.asked.as_deref() {
            return;
        }
        self.reset();
        self.asked = text.map(str::to_owned);
        self.anchor = at;
        if text.is_some() {
            self.timer = Some(now + SHOW_AFTER);
        }
    }

    /// A button was pressed: the tooltip goes, and none comes for the same title.
    pub fn pressed(&mut self) {
        self.reset();
    }

    /// The wheel turned: a tooltip that shows goes.
    pub fn wheel(&mut self) {
        if self.visible {
            self.reset();
        }
    }

    /// The pointer left the window.
    pub fn left(&mut self) {
        self.reset();
        self.asked = None;
    }

    /// Moves the clock on: whether what shows changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        if self.timer.is_some_and(|at| at <= now) {
            self.timer = None;
            self.visible = true;
            self.until = Some(now + HIDE_AFTER);
            return true;
        }
        if self.until.is_some_and(|at| at <= now) {
            self.reset();
            return true;
        }
        false
    }

    /// When the window has to be drawn again though nothing else changes.
    pub fn wake(&self) -> Option<Instant> {
        match (self.timer, self.until) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The text and the place of the tooltip that shows.
    pub fn showing(&self) -> Option<(&str, sk::Point)> {
        if self.visible { self.asked.as_deref().map(|text| (text, self.anchor)) } else { None }
    }
}

/// Where a tooltip of this size stands for a pointer at `anchor` in a window `within` this size
/// (`TooltipAura::GetTooltipBounds`, for a tooltip a cursor brought).
pub fn place(size: (f32, f32), anchor: sk::Point, within: (f32, f32)) -> sk::Rect {
    let (width, height) = size;
    let mut left = anchor.x + OFFSET.0;
    let mut top = anchor.y + OFFSET.1;
    if left < 0.0 {
        left = 0.0;
    }
    if left + width > within.0 {
        left -= left + width - within.0;
    }
    if top + height > within.1 {
        top = anchor.y - height;
    }
    // Then kept inside as far as it fits (`AdjustToFit`).
    let left = left.min(within.0 - width).max(0.0);
    let top = top.min(within.1 - height).max(0.0);
    sk::Rect::from_xywh(left, top, width, height)
}

/// The lines of a tooltip's text and its size, the border and the room round the text counted.
pub fn lines(fonts: &Fonts, text: &str, style: &Style) -> (Vec<crate::text::Shaped>, (f32, f32)) {
    let room = MAX_WIDTH - 2.0 * INSET.0;
    let lines = fonts.wrap(text, style, room);
    let widest = lines.iter().map(|line| line.width).fold(0.0_f32, f32::max).ceil();
    let size = (widest + 2.0 * INSET.0, lines.len() as f32 * style.line + INSET.1 + INSET.2);
    (lines, size)
}

/// Draws the tooltip over the window.
pub fn paint(
    canvas: &sk::Canvas,
    fonts: &Fonts,
    text: &str,
    anchor: sk::Point,
    within: (f32, f32),
) {
    let (lines, size) = lines(fonts, text, &TOOLTIP);
    let rect = place(size, anchor, within);
    let ink = sk::Color4f::new(61.0 / 255.0, 62.0 / 255.0, 64.0 / 255.0, 1.0);
    let mut paint = sk::Paint::new(sk::Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    paint.set_anti_alias(false);
    canvas.draw_rect(rect, &paint);
    paint.set_color4f(ink, None);
    paint.set_style(sk::PaintStyle::Stroke);
    paint.set_stroke_width(1.0);
    canvas.draw_rect(
        sk::Rect::new(rect.left + 0.5, rect.top + 0.5, rect.right - 0.5, rect.bottom - 0.5),
        &paint,
    );
    for (index, line) in lines.iter().enumerate() {
        let top = rect.top + INSET.1 + TOOLTIP.line * index as f32;
        line.draw(canvas, rect.left + INSET.0, line.baseline(top, TOOLTIP.line).round(), ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> sk::Point {
        sk::Point::new(x, y)
    }

    #[test]
    fn a_title_shows_500_ms_after_the_pointer_came_to_it_and_goes_after_10_seconds() {
        let t0 = Instant::now();
        let mut tip = Tip::default();
        tip.moved(t0, at(100.0, 100.0), Some("Remove"), false);
        assert_eq!(tip.wake(), Some(t0 + SHOW_AFTER));
        assert!(!tip.tick(t0 + Duration::from_millis(499)));
        assert!(tip.showing().is_none());
        assert!(tip.tick(t0 + SHOW_AFTER));
        assert_eq!(tip.showing(), Some(("Remove", at(100.0, 100.0))));
        assert_eq!(tip.wake(), Some(t0 + SHOW_AFTER + HIDE_AFTER));
        assert!(tip.tick(t0 + SHOW_AFTER + HIDE_AFTER));
        assert!(tip.showing().is_none());
        // It does not come again for the same title.
        tip.moved(t0 + Duration::from_secs(20), at(101.0, 100.0), Some("Remove"), false);
        assert!(tip.wake().is_none());
    }

    #[test]
    fn moving_on_the_same_title_does_not_start_the_wait_again_and_the_tooltip_stays_put() {
        let t0 = Instant::now();
        let mut tip = Tip::default();
        tip.moved(t0, at(10.0, 10.0), Some("A"), false);
        // Before it shows it follows the pointer, and the wait is the first one.
        tip.moved(t0 + Duration::from_millis(300), at(30.0, 12.0), Some("A"), false);
        assert_eq!(tip.wake(), Some(t0 + SHOW_AFTER));
        tip.tick(t0 + SHOW_AFTER);
        assert_eq!(tip.showing(), Some(("A", at(30.0, 12.0))));
        // Once it shows it stays where it is.
        tip.moved(t0 + Duration::from_millis(900), at(60.0, 20.0), Some("A"), false);
        assert_eq!(tip.showing(), Some(("A", at(30.0, 12.0))));
    }

    #[test]
    fn another_title_or_none_takes_the_tooltip_away_and_waits_again() {
        let t0 = Instant::now();
        let mut tip = Tip::default();
        tip.moved(t0, at(0.0, 0.0), Some("A"), false);
        tip.tick(t0 + SHOW_AFTER);
        let later = t0 + Duration::from_secs(1);
        tip.moved(later, at(5.0, 5.0), Some("B"), false);
        assert!(tip.showing().is_none());
        assert_eq!(tip.wake(), Some(later + SHOW_AFTER));
        tip.moved(later, at(6.0, 5.0), None, false);
        assert!(tip.wake().is_none());
        // A title of blanks is none.
        tip.moved(later, at(7.0, 5.0), Some("   "), false);
        assert!(tip.wake().is_none());
    }

    #[test]
    fn a_press_a_wheel_a_held_button_and_leaving_hide_it() {
        let t0 = Instant::now();
        let shown = || {
            let mut tip = Tip::default();
            tip.moved(t0, at(0.0, 0.0), Some("A"), false);
            tip.tick(t0 + SHOW_AFTER);
            assert!(tip.showing().is_some());
            tip
        };
        let mut tip = shown();
        tip.pressed();
        assert!(tip.showing().is_none() && tip.wake().is_none());
        // A press while it still waits stops the wait.
        let mut waiting = Tip::default();
        waiting.moved(t0, at(0.0, 0.0), Some("A"), false);
        waiting.pressed();
        assert!(waiting.wake().is_none());
        let mut tip = shown();
        tip.wheel();
        assert!(tip.showing().is_none());
        let mut tip = shown();
        tip.moved(t0, at(1.0, 1.0), Some("A"), true);
        assert!(tip.showing().is_none());
        let mut tip = shown();
        tip.left();
        assert!(tip.showing().is_none());
        // And it is asked for again when the pointer is back on the title.
        tip.moved(t0, at(0.0, 0.0), Some("A"), false);
        assert_eq!(tip.wake(), Some(t0 + SHOW_AFTER));
    }

    #[test]
    fn a_tooltip_stands_10_right_and_15_below_the_pointer_and_stays_inside() {
        let r = place((80.0, 24.0), at(100.0, 100.0), (1100.0, 740.0));
        assert_eq!((r.left, r.top, r.width(), r.height()), (110.0, 115.0, 80.0, 24.0));
        // Past the right edge: moved left by as much.
        let r = place((80.0, 24.0), at(1080.0, 100.0), (1100.0, 740.0));
        assert_eq!((r.left, r.right), (1020.0, 1100.0));
        // Past the bottom: above the pointer.
        let r = place((80.0, 24.0), at(100.0, 730.0), (1100.0, 740.0));
        assert_eq!((r.top, r.bottom), (706.0, 730.0));
    }
}
