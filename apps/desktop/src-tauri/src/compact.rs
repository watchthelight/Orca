// <wtl> project: orca | file: apps/desktop/src-tauri/src/compact.rs | author: watchthelight </wtl>
//! The compact player: the main window made small for a Pod, and kept above other windows when
//! the listener asks for that.
//!
//! The small layout is the page's, and the page decides when it shows. A page is granted
//! nothing that sizes, places or layers a window, so it asks the shell for that part with one
//! command that carries two yes-or-no answers. Whatever a page sends, the window ends up
//! either as it stood before or at the one small size below, on a display.
//!
//! It is the same window and the same page throughout, so the Pod, the tray icon and what
//! closing the window does are untouched by any of this.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::{LogicalSize, PhysicalPosition, PhysicalSize, WebviewWindow};

/// How long the window takes from one size to the other: `--t-move` in styles/tokens.css.
const GLIDE: Duration = Duration::from_millis(240);
/// How often the window is moved along the way, about once a frame.
const GLIDE_STEP: Duration = Duration::from_millis(8);

/// The compact player's width in logical pixels. With [`HEIGHT`] it is the size the directive
/// suggests as the least for it.
pub(crate) const WIDTH: f64 = 360.0;
/// The compact player's height in logical pixels.
pub(crate) const HEIGHT: f64 = 160.0;

/// How the full window stood when it was made small.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Full {
    size: PhysicalSize<u32>,
    at: PhysicalPosition<i32>,
    maximized: bool,
}

#[derive(Debug, Default)]
struct Now {
    /// The least size the full window was created with.
    least: Option<LogicalSize<f64>>,
    /// Set while the window is the compact player.
    full: Option<Full>,
    /// Where the compact player stood when it was last left.
    last: Option<PhysicalPosition<i32>>,
}

/// What the shell remembers about the compact player. One per program, kept by Tauri.
#[derive(Debug, Default)]
pub(crate) struct Compact(Mutex<Now>);

impl Compact {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The least size the main window was created with. The window gets it back together with
    /// its full size.
    pub(crate) fn created_with(&self, least: Option<(f64, f64)>) {
        self.now().least = least.map(|(width, height)| LogicalSize::new(width, height));
    }

    /// Makes `window` the compact player, or the full window again.
    ///
    /// `on_top` keeps the compact player above other windows. The full window never is,
    /// whatever is asked. Asking for what already holds changes nothing but that layer.
    /// `glide` moves the window there over a moment instead of at once; the page asks for it
    /// unless Windows' animation effects are off. The page keeps its content hidden meanwhile,
    /// so only the backdrop is drawn at the sizes between.
    pub(crate) fn set(
        &self,
        window: &WebviewWindow,
        on: bool,
        on_top: bool,
        glide: bool,
    ) -> tauri::Result<()> {
        let mut now = self.now();
        match (on, now.full) {
            (true, None) => now.full = Some(shrink(window, now.last, on_top, glide)?),
            (true, Some(_)) => window.set_always_on_top(on_top)?,
            (false, Some(full)) => {
                // Forgotten first: a window that could not be put back is not asked again.
                now.full = None;
                now.last = Some(grow(window, full, now.least, glide)?);
            }
            (false, None) => {}
        }
        Ok(())
    }
}

/// Makes the window small and says how it stood before.
///
/// The first time, the small window's lower right corner goes where the full window's was:
/// that is where the control that asked for it is. After that it goes where it last stood, if
/// a display is still there.
fn shrink(
    window: &WebviewWindow,
    last: Option<PhysicalPosition<i32>>,
    on_top: bool,
    glide: bool,
) -> tauri::Result<Full> {
    let maximized = window.is_maximized()?;
    if maximized {
        // What is remembered is the size and place from before it was maximized. The window
        // is given those back first and maximized again after.
        window.unmaximize()?;
    }
    let full = Full { size: window.inner_size()?, at: window.outer_position()?, maximized };
    let outer = window.outer_size()?;

    window.set_min_size(None::<LogicalSize<f64>>)?;
    if glide {
        // Where it will stand, worked out as below: the small size in this display's pixels,
        // with whatever the window has around its page.
        let scale = window.scale_factor()?;
        let edge = edge(outer, window.inner_size()?);
        let small = PhysicalSize::new(
            (WIDTH * scale).round() as u32 + edge.width,
            (HEIGHT * scale).round() as u32 + edge.height,
        );
        let at = match last {
            Some(at) if on_a_display(window, at, small)? => at,
            _ => corner(full.at, outer, small),
        };
        move_along(window, (full.at, outer), (at, small), edge)?;
    }
    // A window of one size has no edge to pull and nothing to maximize to. A double click on
    // the player, which is all handle, then does nothing.
    window.set_maximizable(false)?;
    window.set_resizable(false)?;
    window.set_size(LogicalSize::new(WIDTH, HEIGHT))?;

    let small = window.outer_size()?;
    let at = match last {
        Some(at) if on_a_display(window, at, small)? => at,
        _ => corner(full.at, outer, small),
    };
    window.set_position(at)?;
    window.set_always_on_top(on_top)?;
    Ok(full)
}

/// Puts the window back as it stood, and says where the compact player was.
fn grow(
    window: &WebviewWindow,
    full: Full,
    least: Option<LogicalSize<f64>>,
    glide: bool,
) -> tauri::Result<PhysicalPosition<i32>> {
    let stood = window.outer_position()?;
    window.set_always_on_top(false)?;
    window.set_maximizable(true)?;
    window.set_resizable(true)?;
    // A window on its way back to another display goes there at once: its pixels differ.
    if glide
        && window
            .monitor_from_point(f64::from(full.at.x), f64::from(full.at.y))?
            .map(|m| m.scale_factor())
            == Some(window.scale_factor()?)
    {
        let outer = window.outer_size()?;
        let edge = edge(outer, window.inner_size()?);
        let to = PhysicalSize::new(full.size.width + edge.width, full.size.height + edge.height);
        move_along(window, (stood, outer), (full.at, to), edge)?;
    }
    // The place first: it may be on a display with another scale, and the size is in that
    // display's pixels.
    window.set_position(full.at)?;
    window.set_size(full.size)?;
    window.set_min_size(least)?;
    if full.maximized {
        window.maximize()?;
    }
    Ok(stood)
}

/// What a window has around its page: nothing for Orca's own frame, kept general all the same.
fn edge(outer: PhysicalSize<u32>, inner: PhysicalSize<u32>) -> PhysicalSize<u32> {
    PhysicalSize::new(
        outer.width.saturating_sub(inner.width),
        outer.height.saturating_sub(inner.height),
    )
}

/// Moves the window from one place and outer size to another over [`GLIDE`], on the
/// standard curve of styles/tokens.css. Tauri has no call that sets both at once, so each step
/// asks for the place and then the size; the event loop takes the two together.
fn move_along(
    window: &WebviewWindow,
    from: (PhysicalPosition<i32>, PhysicalSize<u32>),
    to: (PhysicalPosition<i32>, PhysicalSize<u32>),
    edge: PhysicalSize<u32>,
) -> tauri::Result<()> {
    let started = Instant::now();
    loop {
        let t = (started.elapsed().as_secs_f64() / GLIDE.as_secs_f64()).min(1.0);
        if t >= 1.0 {
            return Ok(());
        }
        let k = standard(t);
        let mix = |a: f64, b: f64| a + (b - a) * k;
        let at = PhysicalPosition::new(
            mix(f64::from(from.0.x), f64::from(to.0.x)).round() as i32,
            mix(f64::from(from.0.y), f64::from(to.0.y)).round() as i32,
        );
        let width = mix(f64::from(from.1.width), f64::from(to.1.width)).round() as u32;
        let height = mix(f64::from(from.1.height), f64::from(to.1.height)).round() as u32;
        window.set_position(at)?;
        window.set_size(PhysicalSize::new(
            width.saturating_sub(edge.width).max(1),
            height.saturating_sub(edge.height).max(1),
        ))?;
        std::thread::sleep(GLIDE_STEP);
    }
}

/// `cubic-bezier(0.2, 0, 0, 1)`, `--ease` in styles/tokens.css, at time `t` from 0 to 1.
fn standard(t: f64) -> f64 {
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

/// Whether the middle of a window of `size` at `at` is on a display, so that enough of it can
/// be seen to take hold of it.
fn on_a_display(
    window: &WebviewWindow,
    at: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
) -> tauri::Result<bool> {
    let x = f64::from(at.x) + f64::from(size.width) / 2.0;
    let y = f64::from(at.y) + f64::from(size.height) / 2.0;
    Ok(window.monitor_from_point(x, y)?.is_some())
}

/// The place that puts the lower right corner of a `small` window on that of a `full` one
/// standing at `at`.
fn corner(
    at: PhysicalPosition<i32>,
    full: PhysicalSize<u32>,
    small: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    fn moved(from: i32, full: u32, small: u32) -> i32 {
        let to = i64::from(from) + i64::from(full) - i64::from(small);
        i32::try_from(to).unwrap_or(from)
    }
    PhysicalPosition::new(
        moved(at.x, full.width, small.width),
        moved(at.y, full.height, small.height),
    )
}

#[cfg(test)]
mod tests {
    use tauri::{PhysicalPosition, PhysicalSize};

    use super::{corner, standard};

    #[test]
    fn the_glide_starts_still_ends_still_and_never_turns_back() {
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
    fn the_compact_player_first_stands_in_the_full_windows_lower_right_corner() {
        let at = corner(
            PhysicalPosition::new(-2400, 120),
            PhysicalSize::new(1664, 1124),
            PhysicalSize::new(554, 254),
        );
        assert_eq!(at, PhysicalPosition::new(-1290, 990));

        // A window that is somehow smaller than the compact player keeps its corner too.
        let at = corner(
            PhysicalPosition::new(10, 10),
            PhysicalSize::new(200, 100),
            PhysicalSize::new(360, 160),
        );
        assert_eq!(at, PhysicalPosition::new(-150, -50));
    }
}
