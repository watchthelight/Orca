// <wtl> project: orca | file: crates/ui/src/placement.rs | author: watchthelight </wtl>
//! Keep a drag target on a work area after a move, a display change or a restore.
#![allow(unsafe_code)]

use windows_gpu::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_gpu::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
};
use windows_gpu::Win32::UI::HiDpi::GetDpiForWindow;
use windows_gpu::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_gpu::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsIconic, IsZoomed, SIZE_MAXIMIZED, SIZE_RESTORED, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowPos, WM_DISPLAYCHANGE, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_NCDESTROY,
    WM_SIZE,
};

/// The middle of the 40 logical pixel bar, clear of the resize edge, dial and caption buttons.
/// The same strip crosses the cover of the compact player. Use it to choose the monitor:
/// most of a window can be visible on a lower display with its entire bar in the gap above.
fn grip(bounds: RECT, dpi: u32) -> RECT {
    let px = |n: i32| (n * dpi as i32 + 48) / 96;
    RECT {
        left: bounds.left + px(6),
        right: bounds.right - px(160),
        top: bounds.top + px(12),
        bottom: bounds.top + px(28),
    }
}

fn correction(bounds: RECT, bar: RECT, work: RECT) -> Option<(i32, i32)> {
    // Keep at least three times the strip's height available to grab. Leave valid
    // placements alone, including snapped windows and windows spanning displays.
    let width = bar.right.min(work.right) - bar.left.max(work.left);
    if bar.top >= work.top && bar.bottom <= work.bottom && width >= 3 * (bar.bottom - bar.top) {
        return None;
    }
    // If the window is larger than the work area, keep its top left corner reachable.
    let x = bounds.left.clamp(work.left, work.left.max(work.right - (bounds.right - bounds.left)));
    let y = bounds.top.clamp(work.top, work.top.max(work.bottom - (bounds.bottom - bounds.top)));
    ((x, y) != (bounds.left, bounds.top)).then_some((x, y))
}

pub fn recover(handle: HWND) {
    let mut bounds = RECT::default();
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: the window thread owns the handle. Both output buffers live through the calls.
    unsafe {
        if IsIconic(handle).as_bool()
            || IsZoomed(handle).as_bool()
            || GetWindowRect(handle, &mut bounds).is_err()
        {
            return;
        }
        let bar = grip(bounds, GetDpiForWindow(handle));
        let monitor = MonitorFromRect(&bar, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut info).as_bool()
            && let Some((x, y)) = correction(bounds, bar, info.rcWork)
            && let Err(error) =
                SetWindowPos(handle, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)
        {
            log::warn!(target: "orca::graphics", "window placement: {error}");
        }
    }
}

// Store the state in the subclass's per-window reference data. A maximized
// window can hide lost normal bounds, even across a round trip to the tray.
const NORMAL: usize = 0;
const MAXIMIZED: usize = 1;
const MOVING: usize = 2;

fn placement_event(state: usize, msg: u32, size: u32) -> (usize, bool) {
    match msg {
        WM_ENTERSIZEMOVE => (MOVING, false),
        WM_EXITSIZEMOVE => (NORMAL, true),
        _ if state == MOVING => (MOVING, false),
        WM_SIZE if size == SIZE_MAXIMIZED => (MAXIMIZED, false),
        WM_SIZE if size == SIZE_RESTORED => (NORMAL, state == MAXIMIZED),
        WM_DISPLAYCHANGE => (state, true),
        _ => (state, false),
    }
}

/// winit does not forward display changes or the end of a native move. Wait until
/// Windows finishes the move so we never fight the pointer or interrupt Snap.
pub fn watch(handle: HWND) {
    // SAFETY: installed on the owning thread. No borrowed state crosses the callback.
    if !unsafe { SetWindowSubclass(handle, Some(message), 1, NORMAL) }.as_bool() {
        log::warn!(target: "orca::graphics", "could not watch window placement");
    }
}

unsafe extern "system" fn message(
    handle: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    state: usize,
) -> LRESULT {
    // SAFETY: remove our own callback at destruction and forward every message unchanged.
    unsafe {
        let (mut next, check) = placement_event(state, msg, w.0 as u32);
        // Dragging to the top edge can maximize before the move loop ends.
        if msg == WM_EXITSIZEMOVE && IsZoomed(handle).as_bool() {
            next = MAXIMIZED;
        }
        if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(handle, Some(message), id);
        } else if next != state && !SetWindowSubclass(handle, Some(message), id, next).as_bool() {
            log::warn!(target: "orca::graphics", "could not update window placement state");
        }
        let result = DefSubclassProc(handle, msg, w, l);
        if check {
            recover(handle);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RECT = RECT { left: 0, top: 48, right: 1920, bottom: 1080 };

    fn window(left: i32, top: i32) -> RECT {
        RECT { left, top, right: left + 900, bottom: top + 640 }
    }

    #[test]
    fn restore_checks_saved_bounds_once_even_after_minimizing() {
        use windows_gpu::Win32::UI::WindowsAndMessaging::SIZE_MINIMIZED;

        let (state, check) = placement_event(NORMAL, WM_SIZE, SIZE_MAXIMIZED);
        assert!(!check);
        let (state, _) = placement_event(state, WM_DISPLAYCHANGE, 0);
        let (state, _) = placement_event(state, WM_SIZE, SIZE_MINIMIZED);
        assert_eq!(placement_event(state, WM_SIZE, SIZE_RESTORED), (NORMAL, true));
        assert_eq!(placement_event(NORMAL, WM_SIZE, SIZE_RESTORED), (NORMAL, false));
    }

    #[test]
    fn dragging_from_maximized_defers_recovery_until_release() {
        let (state, check) = placement_event(MAXIMIZED, WM_ENTERSIZEMOVE, 0);
        assert!(!check);
        assert_eq!(placement_event(state, WM_SIZE, SIZE_RESTORED), (MOVING, false));
        assert_eq!(placement_event(state, WM_DISPLAYCHANGE, 0), (MOVING, false));
        assert_eq!(placement_event(state, WM_EXITSIZEMOVE, 0), (NORMAL, true));
    }

    #[test]
    fn missing_display_and_obscured_bar() {
        for (bounds, expected) in [
            (window(-1800, 100), (0, 100)),
            (window(2020, 40), (1020, 48)),
            (window(50, -100), (50, 48)),
            (window(50, 20), (50, 48)),
            (window(-740, 100), (0, 100)), // only the buttons are visible
            (window(50, 1070), (50, 440)),
        ] {
            assert_eq!(correction(bounds, grip(bounds, 96), WORK), Some(expected));
        }
    }

    #[test]
    fn leave_reachable_places_alone() {
        for bounds in [window(0, 48), window(1020, 48), window(-500, 300), window(1300, 700)] {
            assert_eq!(correction(bounds, grip(bounds, 96), WORK), None);
        }
    }

    #[test]
    fn scaled_bar_on_a_negative_monitor() {
        let work = RECT { left: -2560, top: -800, right: 0, bottom: 800 };
        let bounds = window(-732, -800);
        assert_eq!(correction(bounds, grip(bounds, 144), work), None);
        let bounds = window(-63, -800);
        assert_eq!(correction(bounds, grip(bounds, 144), work), Some((-900, -800)));
    }

    #[test]
    fn oversized_restore_preserves_the_top_left() {
        let bounds = RECT { left: -2100, top: -100, right: 600, bottom: 1600 };
        assert_eq!(correction(bounds, grip(bounds, 96), WORK), Some((0, 48)));
    }
}
