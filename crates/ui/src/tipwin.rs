// <wtl> project: orca | file: crates/ui/src/tipwin.rs | author: watchthelight </wtl>
//! The window a tooltip is shown in. Chromium shows a page's tooltip in a popup of its own
//! (`TooltipAura`, ui/views/corewm/tooltip_aura.cc), so it can reach past the window that
//! asked for it, and the same is done here: a top-level popup that is never made the active
//! window (`WS_EX_NOACTIVATE`), is not in the taskbar (`WS_EX_TOOLWINDOW`) and does not take the
//! pointer (`WS_EX_TRANSPARENT`). It is made when a tooltip comes up and destroyed when it goes,
//! so while no tooltip shows it is nothing: no window, no bitmap, no frame.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::sync::Once;

use skia_safe as sk;
use windows_gpu::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_gpu::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    GetMonitorInfoW, HGDIOBJ, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, ReleaseDC,
    SelectObject,
};
use windows_gpu::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_gpu::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_gpu::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, RegisterClassW,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};
use windows_gpu::core::{PCWSTR, w};

use crate::text::{Fonts, TOOLTIP};
use crate::tooltip::{INSET, lines, place};

/// The popup, while there is one.
#[derive(Debug, Default)]
pub struct Popup {
    hwnd: Option<HWND>,
}

/// The colours of a tooltip: the ground and the ink, which is also the border
/// (`kColorTooltipBackground` and `kColorTooltipForeground`, ui/color/ui_color_mixer.cc, with
/// the primary background and foreground of ui/color/core_default_color_mixer.cc). The ground
/// is the primary background at 0xCC alpha over the window background, which is the same
/// colour, and the ink the primary foreground at 0xDE alpha over that ground.
pub fn colours(dark: bool) -> (sk::Color4f, sk::Color4f) {
    let rgb = |r: u8, g: u8, b: u8| {
        sk::Color4f::new(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 1.0)
    };
    let over = |ground: u8, ink: u8| {
        ((f32::from(ink) * 222.0 + f32::from(ground) * 33.0) / 255.0).round() as u8
    };
    let mix = |ground: (u8, u8, u8), ink: (u8, u8, u8)| {
        rgb(over(ground.0, ink.0), over(ground.1, ink.1), over(ground.2, ink.2))
    };
    if dark {
        // Ground 0x292A2D, ink Google gray 200 (0xE8EAED).
        (rgb(0x29, 0x2A, 0x2D), mix((0x29, 0x2A, 0x2D), (0xE8, 0xEA, 0xED)))
    } else {
        // Ground white, ink Google gray 900 (0x202124).
        (rgb(0xFF, 0xFF, 0xFF), mix((0xFF, 0xFF, 0xFF), (0x20, 0x21, 0x24)))
    }
}

/// Whether apps are set to the dark colours (`AppsUseLightTheme` of the current user). Chromium
/// takes the colours of its own windows, a tooltip among them, from this setting and not from
/// the page's `color-scheme`, which only decides how the page draws; the 2.5.6 program sets no
/// theme on its WebView2 (apps/desktop/src-tauri), which therefore follows the system.
pub fn dark_apps() -> bool {
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: reads one DWORD of the current user's key into a local of the same size.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast::<c_void>()),
            Some(&mut size),
        )
    };
    status.is_ok() && value == 0
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the system's own handling for every message.
    unsafe { DefWindowProcW(window, message, w, l) }
}

fn class() -> PCWSTR {
    static ONCE: Once = Once::new();
    let name = w!("OrcaTooltip");
    ONCE.call_once(|| {
        // SAFETY: registers a plain class once, with the system's own window procedure.
        unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: GetModuleHandleW(None).map(Into::into).unwrap_or_default(),
                lpszClassName: name,
                ..Default::default()
            };
            RegisterClassW(&class);
        }
    });
    name
}

impl Popup {
    /// Whether a tooltip shows.
    pub fn shown(&self) -> bool {
        self.hwnd.is_some()
    }

    /// Shows the text for a pointer at `pointer`, in screen pixels, on a display scaled by
    /// `scale`. The tooltip stands where `place` puts it within the work area of the display
    /// the pointer is on (`TooltipAura::GetTooltipBounds`).
    pub fn show(&mut self, fonts: &Fonts, text: &str, pointer: (i32, i32), scale: f32) {
        self.hide();
        let (ground, ink) = colours(dark_apps());
        let (lines, logical) = lines(fonts, text, &TOOLTIP);
        let width = (logical.0 * scale).ceil() as i32;
        let height = (logical.1 * scale).ceil() as i32;
        let Some(mut surface) = sk::surfaces::raster_n32_premul((width, height)) else { return };
        {
            let canvas = surface.canvas();
            canvas.clear(ground);
            canvas.scale((scale, scale));
            let mut paint = sk::Paint::new(ink, None);
            paint.set_anti_alias(false);
            paint.set_style(sk::PaintStyle::Stroke);
            paint.set_stroke_width(1.0);
            canvas.draw_rect(sk::Rect::new(0.5, 0.5, logical.0 - 0.5, logical.1 - 0.5), &paint);
            for (index, line) in lines.iter().enumerate() {
                let top = INSET.1 + TOOLTIP.line * index as f32;
                line.draw(canvas, INSET.0, line.baseline(top, TOOLTIP.line).round(), ink);
            }
        }
        // SAFETY: plain Win32 calls on handles made and released here; the bitmap's memory is
        // written only through the slice made from the pointer the system gave for it, within
        // the size it was made for.
        unsafe {
            let point = POINT { x: pointer.0, y: pointer.1 };
            let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
            let mut info =
                MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let work = if GetMonitorInfoW(monitor, &mut info).as_bool() {
                info.rcWork
            } else {
                RECT { left: 0, top: 0, right: 1920, bottom: 1080 }
            };
            let spot = place(
                (width as f32, height as f32),
                sk::Point::new((pointer.0 - work.left) as f32, (pointer.1 - work.top) as f32),
                ((work.right - work.left) as f32, (work.bottom - work.top) as f32),
                scale,
            );
            let left = work.left + spot.left.round() as i32;
            let top = work.top + spot.top.round() as i32;
            let Ok(window) = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_TRANSPARENT,
                class(),
                w!(""),
                WS_POPUP,
                left,
                top,
                width,
                height,
                None,
                None,
                GetModuleHandleW(None).ok().map(Into::into),
                None,
            ) else {
                return;
            };
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let header = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0);
            if let Ok(bitmap) = bitmap
                && !bits.is_null()
            {
                let bytes = std::slice::from_raw_parts_mut(
                    bits.cast::<u8>(),
                    (width * height * 4) as usize,
                );
                let image = sk::ImageInfo::new(
                    (width, height),
                    sk::ColorType::BGRA8888,
                    sk::AlphaType::Premul,
                    None,
                );
                if surface.read_pixels(&image, bytes, (width * 4) as usize, (0, 0)) {
                    let old = SelectObject(memory, HGDIOBJ(bitmap.0));
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    let _ = UpdateLayeredWindow(
                        window,
                        Some(screen),
                        Some(&POINT { x: left, y: top }),
                        Some(&SIZE { cx: width, cy: height }),
                        Some(memory),
                        Some(&POINT { x: 0, y: 0 }),
                        COLORREF(0),
                        Some(&blend),
                        ULW_ALPHA,
                    );
                    SelectObject(memory, old);
                }
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            let _ =
                SetWindowPos(window, Some(HWND_TOPMOST), left, top, width, height, SWP_NOACTIVATE);
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            self.hwnd = Some(window);
        }
    }

    /// Takes the tooltip away: the window is destroyed.
    pub fn hide(&mut self) {
        if let Some(window) = self.hwnd.take() {
            // SAFETY: destroys the window this made, on the thread that made it.
            unsafe {
                let _ = DestroyWindow(window);
            }
        }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        self.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(colour: sk::Color4f) -> (u8, u8, u8) {
        let c = colour.to_color();
        (c.r(), c.g(), c.b())
    }

    #[test]
    fn the_light_ink_is_gray_900_at_0xde_over_white() {
        let (ground, ink) = colours(false);
        assert_eq!(bytes(ground), (255, 255, 255));
        assert_eq!(bytes(ink), (61, 62, 64));
    }

    #[test]
    fn the_dark_ink_is_gray_200_at_0xde_over_0x292a2d() {
        let (ground, ink) = colours(true);
        assert_eq!(bytes(ground), (0x29, 0x2A, 0x2D));
        assert_eq!(bytes(ink), (207, 209, 212));
    }
}
