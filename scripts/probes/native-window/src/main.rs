// <wtl> project: orca | file: scripts/probes/native-window/src/main.rs | author: watchthelight </wtl>
//! One window drawn by Skia on Direct3D 12, with the shapes and words of Orca's home screen,
//! to measure what the stack of docs/decisions/0025 costs: the time from the start of the
//! process to the first frame on screen, the memory it holds, and how evenly frames follow
//! each other while something moves.
//!
//!   native-window <fonts folder> <seconds> <x,y or XxY> <out.json>
//!
//! With `ground` as the first word it draws no window: see [`ground`].
//!
//! It is not the program: no engine, no tray, no player. The numbers are what the stack costs
//! at least, not what the new interface will cost. The words are drawn the way
//! `scripts/probes/text-match` found the browser draws them. A dot crosses the window for the
//! given seconds, so that every frame differs from the one before, and each frame's time is
//! taken when `Present` returns. Then the window stays still for two seconds, and the probe
//! writes what it saw and ends.

use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Instant,
};

use skia_safe as sk;
use windows::Win32::{
    Foundation::{FILETIME, HWND},
    Graphics::{
        Direct3D::D3D_FEATURE_LEVEL_11_0,
        Direct3D12::{D3D12_RESOURCE_STATE_COMMON, D3D12CreateDevice, ID3D12Device},
        Dwm::{DWM_TIMING_INFO, DwmGetCompositionTimingInfo},
        Dxgi::{
            Common::{
                DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC,
                DXGI_STANDARD_MULTISAMPLE_QUALITY_PATTERN,
            },
            CreateDXGIFactory1, DXGI_ADAPTER_FLAG, DXGI_ADAPTER_FLAG_NONE,
            DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1,
            DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIAdapter1,
            IDXGIFactory4, IDXGISwapChain3,
        },
    },
    System::{
        SystemInformation::GetSystemTimeAsFileTime,
        Threading::{GetCurrentProcess, GetProcessTimes},
    },
};
use windows::core::Interface;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowAttributes, WindowId},
};

const BUFFERS: usize = 2;
const WIDTH: f32 = 1100.0;
const HEIGHT: f32 = 740.0;

/// Milliseconds since Windows made this process.
fn since_process_start() -> f64 {
    let ticks =
        |time: FILETIME| ((time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64) as f64;
    let (mut made, mut exit, mut kernel, mut user) =
        (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: the four pointers are to FILETIME values that live for the call.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut made, &mut exit, &mut kernel, &mut user) }
        .unwrap();
    // SAFETY: no arguments.
    let now = unsafe { GetSystemTimeAsFileTime() };
    (ticks(now) - ticks(made)) / 10_000.0
}

struct Words {
    shaper: sk::Shaper,
    sans: sk::Typeface,
}

impl Words {
    fn new(fonts: &Path) -> Self {
        let manager = sk::FontMgr::new();
        let data = fs::read(fonts.join("dm-sans.ttf")).unwrap();
        let sans = manager.new_from_data(sk::Data::new_copy(&data), None).unwrap();
        Self { shaper: sk::Shaper::new(manager), sans }
    }

    /// One line of the sans, its left end at `x` and its baseline at `baseline`, in device
    /// pixels, drawn as the browser draws Orca's text (docs/decisions/0025).
    #[allow(clippy::too_many_arguments)]
    fn line(
        &self,
        canvas: &sk::Canvas,
        scale: f32,
        text: &str,
        x: f32,
        baseline: f32,
        size: f32,
        weight: f32,
        color: (u8, u8, u8),
    ) {
        let tag = |t: &[u8; 4]| {
            sk::FourByteTag::from_chars(t[0] as char, t[1] as char, t[2] as char, t[3] as char)
        };
        let coordinates = [
            sk::font_arguments::variation_position::Coordinate {
                axis: tag(b"wght"),
                value: weight,
            },
            sk::font_arguments::variation_position::Coordinate {
                axis: tag(b"opsz"),
                value: size.clamp(9.0, 40.0),
            },
        ];
        let arguments = sk::FontArguments::new().set_variation_design_position(
            sk::font_arguments::VariationPosition { coordinates: &coordinates },
        );
        let face = self.sans.clone_with_arguments(&arguments).unwrap();
        let mut font = sk::Font::from_typeface(face, size * scale);
        font.set_subpixel(true);
        font.set_edging(sk::font::Edging::SubpixelAntiAlias);
        font.set_baseline_snap(true);
        let (_, metrics) = font.metrics();
        let Some((blob, _)) = self.shaper.shape_text_blob(text, &font, true, 100_000.0, (0.0, 0.0))
        else {
            return;
        };
        let mut paint = sk::Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(sk::Color::from_rgb(color.0, color.1, color.2));
        canvas.draw_text_blob(&blob, (x * scale, baseline * scale + metrics.ascent), &paint);
    }
}

struct Drawing {
    window: Window,
    swap_chain: IDXGISwapChain3,
    context: sk::gpu::DirectContext,
    surfaces: Vec<(sk::Surface, sk::gpu::BackendRenderTarget)>,
    words: Words,
    scale: f32,
}

fn adapter_and_device(factory: &IDXGIFactory4) -> (IDXGIAdapter1, ID3D12Device, String) {
    for index in 0.. {
        // SAFETY: a plain COM call; it fails past the last adapter, which ends the search.
        let adapter = unsafe { factory.EnumAdapters1(index) }
            .expect("no graphics adapter can do Direct3D 12");
        // SAFETY: a plain COM call on the adapter just received.
        let description = unsafe { adapter.GetDesc1() }.unwrap();
        if (DXGI_ADAPTER_FLAG(description.Flags as _) & DXGI_ADAPTER_FLAG_SOFTWARE)
            != DXGI_ADAPTER_FLAG_NONE
        {
            continue;
        }
        let mut device = None;
        // SAFETY: `device` outlives the call that fills it.
        if unsafe { D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device) }.is_ok() {
            let name = String::from_utf16_lossy(&description.Description);
            return (adapter, device.unwrap(), name.trim_end_matches('\0').to_string());
        }
    }
    unreachable!()
}

impl Drawing {
    fn new(event_loop: &ActiveEventLoop, fonts: &Path, at: (f64, f64)) -> (Self, String) {
        let attributes = WindowAttributes::default()
            .with_title("Orca native window probe")
            .with_decorations(false)
            .with_resizable(false)
            .with_inner_size(LogicalSize::new(WIDTH as f64, HEIGHT as f64))
            .with_position(LogicalPosition::new(at.0, at.1));
        let window = event_loop.create_window(attributes).unwrap();
        let hwnd = HWND(u64::from(window.id()) as *mut _);
        let size = window.inner_size();
        let scale = window.scale_factor() as f32;

        // SAFETY: plain COM calls with values that live for each call.
        let factory: IDXGIFactory4 = unsafe { CreateDXGIFactory1() }.unwrap();
        let (adapter, device, adapter_name) = adapter_and_device(&factory);
        // SAFETY: as above.
        let queue = unsafe { device.CreateCommandQueue(&Default::default()) }.unwrap();
        let backend = sk::gpu::d3d::BackendContext {
            adapter,
            device,
            queue,
            memory_allocator: None,
            protected_context: sk::gpu::Protected::No,
        };
        // SAFETY: the adapter, device and queue belong together and live as long as the context.
        let mut context = unsafe { sk::gpu::direct_contexts::make_d3d(&backend, None) }.unwrap();
        let description = DXGI_SWAP_CHAIN_DESC1 {
            Width: size.width,
            Height: size.height,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: BUFFERS as u32,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        // SAFETY: the queue and the window handle are alive, the description lives for the call.
        let swap_chain: IDXGISwapChain3 = unsafe {
            factory.CreateSwapChainForHwnd(&backend.queue, hwnd, &description, None, None)
        }
        .unwrap()
        .cast()
        .unwrap();
        // No pixel layout and the browser's text contrast and gamma: docs/decisions/0025.
        let props = sk::SurfaceProps::new_with_text_properties(
            sk::SurfacePropsFlags::empty(),
            sk::PixelGeometry::Unknown,
            1.0,
            0.0,
        );
        let surfaces = (0..BUFFERS)
            .map(|index| {
                // SAFETY: the index is below the number of buffers the chain was made with.
                let resource = unsafe { swap_chain.GetBuffer(index as u32) }.unwrap();
                let target = sk::gpu::backend_render_targets::make_d3d(
                    (size.width as i32, size.height as i32),
                    &sk::gpu::d3d::TextureResourceInfo {
                        resource,
                        alloc: None,
                        resource_state: D3D12_RESOURCE_STATE_COMMON,
                        format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        sample_count: 1,
                        level_count: 0,
                        sample_quality_pattern: DXGI_STANDARD_MULTISAMPLE_QUALITY_PATTERN,
                        protected: sk::gpu::Protected::No,
                    },
                );
                let surface = sk::gpu::surfaces::wrap_backend_render_target(
                    &mut context,
                    &target,
                    sk::gpu::SurfaceOrigin::TopLeft,
                    sk::ColorType::RGBA8888,
                    None,
                    Some(&props),
                )
                .unwrap();
                (surface, target)
            })
            .collect();
        (
            Self { window, swap_chain, context, surfaces, words: Words::new(fonts), scale },
            adapter_name,
        )
    }

    /// The home screen's shapes and words, and a dot at `moved` of the way across.
    fn frame(&mut self, moved: f32) {
        // SAFETY: a plain COM call.
        let index = unsafe { self.swap_chain.GetCurrentBackBufferIndex() } as usize;
        let scale = self.scale;
        let surface = &mut self.surfaces[index].0;
        let canvas = surface.canvas();
        canvas.save();
        let rgb = |r: u8, g: u8, b: u8| sk::Color::from_rgb(r, g, b);
        let mut ground = sk::Paint::default();
        #[allow(deprecated)]
        ground.set_shader(sk::Shader::linear_gradient(
            ((0.0, 0.0), (WIDTH * scale, HEIGHT * scale)),
            [rgb(255, 250, 231), rgb(242, 200, 174)].as_slice(),
            None,
            sk::TileMode::Clamp,
            None,
            None,
        ));
        canvas.draw_paint(&ground);
        let round = |x: f32, y: f32, w: f32, h: f32, r: f32| {
            sk::RRect::new_rect_xy(
                sk::Rect::from_xywh(x * scale, y * scale, w * scale, h * scale),
                r * scale,
                r * scale,
            )
        };
        let mut fill = sk::Paint::default();
        fill.set_anti_alias(true);
        fill.set_color(rgb(74, 58, 48));
        canvas.draw_rrect(round(391.0, 351.0, 320.0, 54.0, 12.0), &fill);
        fill.set_color(sk::Color::from_argb(96, 255, 255, 255));
        canvas.draw_rrect(round(391.0, 417.0, 320.0, 54.0, 12.0), &fill);
        fill.set_color(rgb(30, 215, 96));
        canvas.draw_circle((409.0 * scale, 299.0 * scale), 18.0 * scale, &fill);
        let (ink, soft, light) = ((73, 55, 45), (99, 79, 66), (255, 246, 223));
        let words = &self.words;
        words.line(canvas, scale, "Orca", 48.66, 25.0, 16.0, 600.0, ink);
        words.line(canvas, scale, "Spotify", 438.0, 295.0, 16.0, 600.0, ink);
        words.line(canvas, scale, "Connected", 438.0, 313.0, 12.0, 400.0, soft);
        words.line(canvas, scale, "Create a Pod", 501.59, 382.0, 16.0, 500.0, light);
        words.line(canvas, scale, "Join a Pod", 511.48, 448.0, 16.0, 500.0, ink);
        words.line(canvas, scale, "Settings", 47.0, 717.0, 14.0, 400.0, soft);
        words.line(canvas, scale, "Friends", 570.47, 717.0, 14.0, 400.0, soft);
        words.line(canvas, scale, "2.5.6", 1053.7, 716.0, 12.0, 400.0, soft);
        fill.set_color(rgb(73, 55, 45));
        canvas.draw_circle(
            ((40.0 + moved * (WIDTH - 80.0)) * scale, 60.0 * scale),
            5.0 * scale,
            &fill,
        );
        canvas.restore();
        if self.context.flush_and_submit_surface(surface, None).is_err() {
            return;
        }
        // SAFETY: a plain COM call. One: wait for the display's next refresh.
        unsafe { self.swap_chain.Present(1, DXGI_PRESENT::default()) }.unwrap();
    }
}

struct Probe {
    fonts: PathBuf,
    seconds: f32,
    at: (f64, f64),
    out: PathBuf,
    drawing: Option<Drawing>,
    adapter: String,
    first_frame_ms: Option<f64>,
    window_ms: f64,
    moving_since: Option<Instant>,
    still_since: Option<Instant>,
    frames: Vec<f64>,
    last: Option<Instant>,
}

impl Probe {
    fn finish(&self) {
        let mut sorted = self.frames.clone();
        sorted.sort_by(f64::total_cmp);
        let at = |share: f64| {
            sorted
                .get(((sorted.len() as f64 - 1.0) * share).round() as usize)
                .copied()
                .unwrap_or(0.0)
        };
        let mut timing =
            DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
        // SAFETY: the structure carries its own size and lives for the call.
        let refresh = match unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut timing) } {
            Ok(()) if timing.rateRefresh.uiDenominator > 0 => {
                timing.rateRefresh.uiNumerator as f64 / timing.rateRefresh.uiDenominator as f64
            }
            _ => 0.0,
        };
        let period = if refresh > 0.0 { 1000.0 / refresh } else { 0.0 };
        let late = sorted.iter().filter(|ms| period > 0.0 && **ms > period * 1.5).count();
        let scale = self.drawing.as_ref().map_or(0.0, |drawing| drawing.scale);
        let text = format!(
            "{{\n \"adapter\": \"{}\",\n \"scale\": {},\n \"window_ms\": {:.1},\n \"first_frame_ms\": {:.1},\n \"compositor_hz\": {:.2},\n \"frames\": {},\n \"frame_ms\": {{ \"p50\": {:.2}, \"p95\": {:.2}, \"p99\": {:.2}, \"max\": {:.2} }},\n \"frames_over_one_and_a_half_periods\": {}\n}}\n",
            self.adapter,
            scale,
            self.window_ms,
            self.first_frame_ms.unwrap_or(0.0),
            refresh,
            sorted.len(),
            at(0.5),
            at(0.95),
            at(0.99),
            sorted.last().copied().unwrap_or(0.0),
            late
        );
        fs::write(&self.out, &text).unwrap();
        print!("{text}");
    }
}

impl ApplicationHandler for Probe {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.drawing.is_none() {
            let (drawing, adapter) = Drawing::new(event_loop, &self.fonts, self.at);
            self.window_ms = since_process_start();
            self.adapter = adapter;
            drawing.window.request_redraw();
            self.drawing = Some(drawing);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                let Some(drawing) = self.drawing.as_mut() else { return };
                let since = *self.moving_since.get_or_insert_with(Instant::now);
                let moved = (since.elapsed().as_secs_f32() / self.seconds).min(1.0);
                drawing.frame(moved);
                let now = Instant::now();
                if self.first_frame_ms.is_none() {
                    self.first_frame_ms = Some(since_process_start());
                } else if let Some(last) = self.last
                    && moved < 1.0
                {
                    self.frames.push((now - last).as_secs_f64() * 1000.0);
                }
                self.last = Some(now);
                if moved < 1.0 {
                    drawing.window.request_redraw();
                } else if self.still_since.is_none() {
                    self.still_since = Some(now);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Still for the idle seconds the caller asked for after the dot arrived, then done.
        if let Some(since) = self.still_since {
            let idle = env::var("NATIVE_WINDOW_IDLE_SECONDS")
                .ok()
                .and_then(|text| text.parse::<f32>().ok())
                .unwrap_or(2.0);
            if since.elapsed().as_secs_f32() >= idle {
                self.finish();
                event_loop.exit();
            } else {
                event_loop.set_control_flow(ControlFlow::wait_duration(
                    std::time::Duration::from_millis(100),
                ));
            }
        }
    }
}

/// `native-window ground <out.png> <angle> <six colours as rrggbb> [dither]`: the window's
/// ground as the style sheet asks for it, `linear-gradient(in oklab <angle>, ...)` with the
/// six stops at 0, 20, 40, 60, 82 and 100 percent, drawn by Skia into a picture of 1100 by
/// 740, to lay over the browser's (scripts/ab/compare.py).
fn ground(arguments: &[String]) {
    let (w, h) = (WIDTH, HEIGHT);
    let turn = arguments[3].parse::<f32>().unwrap().to_radians();
    // A CSS angle: 0 points up and it turns clockwise. The line runs through the middle and is
    // as long as the box is wide along it.
    let (dx, dy) = (turn.sin(), -turn.cos());
    let half = ((w * dx).abs() + (h * dy).abs()) / 2.0;
    let (from, to) =
        ((w / 2.0 - dx * half, h / 2.0 - dy * half), (w / 2.0 + dx * half, h / 2.0 + dy * half));
    let colors: Vec<sk::Color4f> = arguments[4..10]
        .iter()
        .map(|hex| {
            let n = u32::from_str_radix(hex, 16).unwrap();
            sk::Color4f::new(
                ((n >> 16) & 255) as f32 / 255.0,
                ((n >> 8) & 255) as f32 / 255.0,
                (n & 255) as f32 / 255.0,
                1.0,
            )
        })
        .collect();
    let places = [0.0, 0.2, 0.4, 0.6, 0.82, 1.0];
    let interpolation = sk::gradient::Interpolation {
        in_premul: sk::gradient::interpolation::InPremul::Yes,
        color_space: sk::gradient::interpolation::ColorSpace::OKLab,
        hue_method: sk::gradient::interpolation::HueMethod::Shorter,
    };
    let gradient = sk::gradient::Gradient::new(
        sk::gradient::Colors::new(&colors, Some(&places), sk::TileMode::Clamp, None),
        interpolation,
    );
    let mut paint = sk::Paint::default();
    paint.set_shader(sk::gradient::shaders::linear_gradient((from, to), &gradient, None));
    paint.set_dither(arguments.get(10).is_some());
    let mut surface = sk::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
    surface.canvas().draw_paint(&paint);
    #[allow(deprecated)]
    let data = surface.image_snapshot().encode_to_data(sk::EncodedImageFormat::PNG).unwrap();
    fs::write(&arguments[2], data.as_bytes()).unwrap();
}

fn main() {
    // The four words come as arguments, or from the environment for a caller that can only set
    // that (scripts/probes/window-capture.ps1): NATIVE_WINDOW_FONTS, _SECONDS, _AT and _OUT.
    let arguments: Vec<String> = env::args().collect();
    if arguments.get(1).is_some_and(|word| word == "ground") {
        return ground(&arguments);
    }
    let word = |index: usize, name: &str| {
        arguments
            .get(index)
            .cloned()
            .or_else(|| env::var(name).ok())
            .unwrap_or_else(|| panic!("{name} is missing"))
    };
    let place = word(3, "NATIVE_WINDOW_AT");
    let mut at = place.split([',', 'x']).map(|part| part.parse::<f64>().unwrap());
    let mut probe = Probe {
        fonts: PathBuf::from(word(1, "NATIVE_WINDOW_FONTS")),
        seconds: word(2, "NATIVE_WINDOW_SECONDS").parse().unwrap(),
        at: (at.next().unwrap(), at.next().unwrap()),
        out: PathBuf::from(word(4, "NATIVE_WINDOW_OUT")),
        drawing: None,
        adapter: String::new(),
        first_frame_ms: None,
        window_ms: 0.0,
        moving_since: None,
        still_since: None,
        frames: Vec::new(),
        last: None,
    };
    let event_loop = EventLoop::new().unwrap();
    event_loop.run_app(&mut probe).unwrap();
}
