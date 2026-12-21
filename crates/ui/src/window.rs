// <wtl> project: orca | file: crates/ui/src/window.rs | author: watchthelight </wtl>
//! The window: one frameless window of Orca's own, drawn by Skia on Direct3D 12 with up to four
//! samples a pixel, as WebView2 draws its pages (docs/decisions/0025). It turns the pointer,
//! the keyboard and a screen reader's requests into what the screen asked for, and draws a
//! frame whenever something changed or a transition is on its way, and not otherwise.
#![allow(unsafe_code)]

use std::time::{Duration, Instant};

use accesskit_winit::Adapter;
use skia_safe as sk;
use windows_gpu::Win32::Foundation::HWND;
use windows_gpu::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_COMMON;
use windows_gpu::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC, DXGI_STANDARD_MULTISAMPLE_QUALITY_PATTERN,
};
use windows_gpu::Win32::Graphics::Dxgi::{
    DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIOutput, IDXGISwapChain3,
};
use windows_gpu::core::Interface;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as Pressed, NamedKey};
use winit::platform::windows::MonitorHandleExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{CursorIcon, ResizeDirection, Window, WindowAttributes, WindowId};

use crate::anim::{Key, Tweens};
use crate::frame_log::{self, FrameLog, Timing};
use crate::glide::{Box4, Glide};
use crate::gpu::{Card, NoCard};
use crate::scroll::{self, How, Scrolls};
use crate::text::{Fonts, surface_props};
use crate::tree::{Control, Hit, Node, Tree};
use crate::vsync::Vsync;

/// How many buffers the swap chain has.
/// Three, so the card always has a buffer the compositor is done with: with two, a frame
/// presented without waiting sometimes found the other still held and its submit stalled for
/// 7 to 17 ms (2026-12-17, next track and row drag in the test machine).
const BUFFERS: u32 = 3;
/// Where in the refresh a frame drawn on a beat is presented: past the slowest moving frame
/// measured (5.1 ms at p95, row drag, 2026-12-17) and well before the next refresh. A frame
/// that takes longer is presented as soon as it is done.
const PRESENT_AFTER_BEAT: Duration = Duration::from_millis(6);

// At 165 Hz a whole refresh takes 6.06 ms. Sleeping for six plus the timer's
// rounding cost a frame every few beats. Leave at least half a refresh free.
fn present_delay(millihertz: Option<u32>) -> Duration {
    let half = millihertz.and_then(|rate| Duration::from_millis(500_000).checked_div(rate));
    half.map_or(PRESENT_AFTER_BEAT, |time| time.min(PRESENT_AFTER_BEAT))
}

#[cfg(test)]
mod pacing_tests {
    use super::*;

    #[test]
    fn leave_half_a_refresh_for_the_compositor_on_fast_displays() {
        for rate in [None, Some(0), Some(60_000)] {
            assert_eq!(present_delay(rate), Duration::from_millis(6));
        }
        for rate in [120_000, 165_000, 240_000] {
            assert!(present_delay(Some(rate)) * 2 <= Duration::from_secs(1000) / rate);
        }
    }
}

/// What a window asks of the program around it.
#[derive(Clone, Debug)]
pub struct Options {
    pub title: String,
    /// The window's size in CSS pixels.
    pub size: (f32, f32),
    pub min_size: (f32, f32),
    /// Where the window opens, in the display's own units, if not where Windows puts it.
    pub at: Option<(f64, f64)>,
    pub resizable: bool,
    /// Samples a pixel: 4, as WebView2 draws.
    pub samples: usize,
    /// The window's own picture for the taskbar and Alt+Tab: RGBA pixels, width, height.
    pub icon: Option<(Vec<u8>, u32, u32)>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            title: "Orca".into(),
            size: (1100.0, 740.0),
            min_size: (360.0, 160.0),
            at: None,
            resizable: true,
            samples: 4,
            icon: None,
        }
    }
}

/// What a screen may ask of its window while it is built or answers an event.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Minimize,
    ToggleMaximize,
    Close,
    /// Puts the keyboard's focus on a control.
    Focus(Key),
    /// Puts the focus on a control without drawing it, as a script's `focus()` after a pointer
    /// press does under `:focus-visible`: the ring comes when a key is pressed.
    FocusQuiet(Key),
    /// Takes the keyboard's focus off every control.
    Blur,
    /// Puts a scrolling region (by its name's key) at this offset at once, kept inside what it
    /// can scroll when it is next built (`scrollTop = n`).
    ScrollTo(Key, f32),
    /// Another frame at this moment, though nothing else changes (a caret's blink, a clock).
    WakeAt(Instant),
    /// Where the text being typed stands, in CSS pixels of the window: an input method puts
    /// its window by it.
    TypingAt(sk::Rect),
    /// Puts text on the clipboard.
    Copy(String),
    /// Takes the window out of sight. A program that keeps a tray icon brings it back with
    /// [`Waker::show`].
    Hide,
    /// Brings the window up from the tray, from a minimized state or from behind others.
    Show,
    /// The window as the compact player (a small fixed size in the lower right corner of where
    /// the full window stood, or where it was last put) or as the full window again. `least` is
    /// the full window's smallest size, given back when it grows.
    Compact {
        on: bool,
        on_top: bool,
        size: (f32, f32),
        least: (f32, f32),
    },
    /// Ends the loop: the program closes its window and returns from [`run`].
    Exit,
}

/// The keys held with a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What an input method sends while a word is composed in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compose {
    /// The word so far, and where its own caret stands in it (bytes), if it shows one.
    Preedit(String, Option<(usize, usize)>),
    /// The word is done: this text goes in.
    Commit(String),
}

/// What a screen knows of its window when it builds a frame.
pub struct Frame<'a> {
    pub fonts: &'a Fonts,
    pub tweens: &'a mut Tweens,
    /// The window's size in CSS pixels.
    pub size: (f32, f32),
    /// Device pixels to one CSS pixel.
    pub scale: f32,
    pub hovered: Option<Key>,
    /// The control the pointer was pressed on and is still held over.
    pub pressed: Option<Key>,
    pub focused: Option<Key>,
    /// The focus was moved by the keyboard, so it is drawn (`:focus-visible`).
    pub focus_visible: bool,
    /// The window has the focus.
    pub active: bool,
    pub maximized: bool,
    /// Shift is held: a press extends the selection.
    pub shift: bool,
    scrolls: Option<&'a Scrolls>,
    /// Offsets a picture drawn off screen puts regions at (`hold_scroll`).
    held_scrolls: Vec<(Key, f32)>,
    commands: &'a mut Vec<Command>,
}

impl std::fmt::Debug for Frame<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Frame")
            .field("size", &self.size)
            .field("hovered", &self.hovered)
            .finish_non_exhaustive()
    }
}

impl<'a> Frame<'a> {
    /// A frame for a picture drawn off screen: no pointer, no focus, the window active.
    pub fn still(
        fonts: &'a Fonts,
        tweens: &'a mut Tweens,
        size: (f32, f32),
        scale: f32,
        commands: &'a mut Vec<Command>,
    ) -> Self {
        Self {
            fonts,
            tweens,
            size,
            scale,
            hovered: None,
            pressed: None,
            focused: None,
            focus_visible: false,
            active: true,
            maximized: false,
            shift: false,
            scrolls: None,
            held_scrolls: Vec::new(),
            commands,
        }
    }

    /// Every region scrolled away from its top and where it is going, as the last frame left them.
    pub fn scrolled_regions(&self) -> Vec<(Key, f32)> {
        let mut out = self.scrolls.map(Scrolls::scrolled).unwrap_or_default();
        for (key, at) in &self.held_scrolls {
            if *at > 0.0 && !out.iter().any(|(k, _)| k == key) {
                out.push((*key, *at));
            }
        }
        out
    }

    /// This frame's offset before layout and the target, so a virtual list
    /// can build the rows that will be visible when the frame is painted.
    pub fn scroll_of(&self, region: Key) -> (f32, f32) {
        if let Some((_, at)) = self.held_scrolls.iter().find(|(key, _)| *key == region) {
            return (*at, *at);
        }
        self.scrolls.map_or((0.0, 0.0), |scrolls| (scrolls.preview(region), scrolls.target(region)))
    }

    /// For a picture drawn off screen: the region of this key stands scrolled by `offset`. The
    /// screen reads it with `scroll_of`, and whoever lays the picture out puts the region there
    /// with `held_scrolls`.
    pub fn hold_scroll(&mut self, region: Key, offset: f32) {
        self.held_scrolls.retain(|(key, _)| *key != region);
        self.held_scrolls.push((region, offset));
    }

    /// The offsets put with `hold_scroll`.
    pub fn held_scrolls(&self) -> &[(Key, f32)] {
        &self.held_scrolls
    }

    pub fn command(&mut self, command: Command) {
        self.commands.push(command);
    }
}

/// Which change a [`Command::Compact`] asked for, for [`Event::CompactFailed`]: the compact
/// player, the full window again, or only the layer of the compact player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompactAsk {
    Open,
    Full,
    OnTop,
}

/// What reaches a screen besides building frames.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A control was pressed and let go over it, or activated from the keyboard or a screen
    /// reader.
    Activate(Key),
    /// A double click on a control marked with [`Node::double`].
    Double(Key),
    /// A key that no control took, or one for the control that takes typing, with the text it
    /// types, if any.
    Key { key: Pressed, text: Option<String>, mods: Mods },
    /// A press on a control that takes typing: where in it (from its top left), and the count
    /// of quick presses (two selects a word, three the whole line).
    Press { key: Key, at: sk::Point, clicks: u8 },
    /// The pointer's button went down, over this control or over none: what a popover that
    /// closes on a press elsewhere is told (`light dismiss`). It comes before the press' own
    /// events.
    PointerDown(Option<Key>),
    /// The pointer moved while it held that control.
    Drag { key: Key, at: sk::Point },
    /// A slider ([`Node::slider`]) was pressed, held and moved over, or let go (`last`): where
    /// the knob would stand, 0 to 1 of its travel, which the pointer's place gives as the
    /// browser's range control reads it. A slider is not activated by the pointer.
    Slide { key: Key, at: f32, last: bool },
    /// A handle ([`Node::carry`]) was pressed, moved while held, or let go: where the pointer is
    /// in the window and where the handle is, in the window's pixels, and how far the region
    /// the part lies in ([`Node::carry_in`]) is scrolled, 0 for a handle that names none. The
    /// window scrolls that region itself while the pointer rests near its edge, and says so
    /// with a `Moved` of the same pointer and a new `scroll`.
    Carry { key: Key, at: sk::Point, rect: sk::Rect, scroll: f32, phase: Carrying },
    /// An input method's word for the control with the focus.
    Compose(Compose),
    /// A press landed on nothing that takes it, outside the boxes of the top layer, while the
    /// app said it can be dismissed ([`App::dismissable`]): the light dismiss of a popover.
    Away,
    /// The window has come to the size a [`Command::Compact`] asked for, at once or after its
    /// glide: the compact player's layout, or the full one, can be drawn.
    Compacted,
    /// A [`Command::Compact`] could not be done, and why in the system's words. `what` says
    /// which change it was.
    CompactFailed { what: CompactAsk, why: String },
    /// Something outside the window asked for a new frame (the program's state changed).
    Woken,
    /// The window's close button or Alt+F4.
    CloseRequested,
    /// A [`Command::Copy`] could not put its text on the clipboard.
    CopyFailed,
    /// Whether anybody can see the window now: it went out of sight or into the taskbar
    /// (`false`), or came back (`true`).
    Seen(bool),
}

/// How far a carry has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carrying {
    /// The handle was pressed.
    Taken,
    /// The pointer moved with the handle held.
    Moved,
    /// The button was let go.
    Dropped,
    /// Escape was pressed with the handle held: the carry is over and nothing is dropped.
    Cancelled,
}

/// The screen of a window: what it shows, and what it does with events.
pub trait App {
    fn view(&mut self, frame: &mut Frame) -> Node;
    fn event(&mut self, event: Event, frame: &mut Frame);

    /// The window exists (it is still out of sight) and the card is ready to draw. `displays`
    /// are the sizes in pixels of the displays the system has.
    fn created(&mut self, _displays: &[(u32, u32)]) {}

    /// The first frame was presented and the window has been shown.
    fn presented(&mut self) {}

    /// Whether a press on nothing is an event for the app ([`Event::Away`]): a popover is open.
    /// Asked at each such press, never while nothing is pressed, so nothing is drawn for it.
    fn dismissable(&self) -> bool {
        false
    }

    /// Whether what a [`Event::Woken`] brought changes what is shown. When it does not, the
    /// window is not drawn anew: nothing shown moved, so nothing is made and nothing presented.
    fn changed(&mut self) -> bool {
        true
    }

    /// Overlay stages to paint once before the full screens and their crossings.
    /// The first stage runs on the off-screen surface before the window accepts input.
    fn warm_first(&mut self, _frame: &mut Frame) -> Vec<Node> {
        Vec::new()
    }

    /// Screens the app can build that are not on show, for the window to paint out of sight
    /// once, so that the card has built what they need before one is on show.
    fn warm(&mut self, _frame: &mut Frame) -> Vec<Node> {
        Vec::new()
    }
}

/// Wakes the window from another thread: the program's state changed.
#[derive(Clone, Debug)]
pub struct Waker(EventLoopProxy<UserEvent>);

impl Waker {
    pub fn wake(&self) {
        let _ = self.0.send_event(UserEvent::Wake);
    }

    /// Brings the window up, from the tray or from behind other windows.
    pub fn show(&self) {
        let _ = self.0.send_event(UserEvent::Show);
    }

    /// Ends the loop, from any thread.
    pub fn exit(&self) {
        let _ = self.0.send_event(UserEvent::Exit);
    }
}

#[derive(Debug)]
enum UserEvent {
    Wake,
    Show,
    Exit,
    Access(accesskit_winit::Event),
    /// The display refreshed while something moves (`vsync`).
    Beat,
}

impl From<accesskit_winit::Event> for UserEvent {
    fn from(event: accesskit_winit::Event) -> Self {
        UserEvent::Access(event)
    }
}

/// Why the window could not run.
#[derive(Debug)]
pub enum RunError {
    Loop(winit::error::EventLoopError),
    Card(NoCard),
    Fonts(crate::text::NoFont),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::Loop(error) => write!(f, "the window's event loop: {error}"),
            RunError::Card(error) => write!(f, "{error}"),
            RunError::Fonts(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for RunError {}

/// The swap chain and the surfaces Skia draws into.
struct Screen {
    swap_chain: IDXGISwapChain3,
    buffers: Vec<sk::Surface>,
    /// The off-screen surface every frame is drawn into first.
    sampled: Option<sk::Surface>,
    width: u32,
    height: u32,
}

/// A handle held that carries a part along a scrolling region.
#[derive(Clone, Copy, Debug)]
struct Carried {
    key: Key,
    region: Key,
    /// When the list was last carried along, while the pointer rests in an edge zone.
    last: Option<Instant>,
}

/// The window while it is open.
struct Open {
    window: Window,
    monitor: isize,
    present_delay: Duration,
    card: Card,
    screen: Screen,
    access: Adapter,
}

impl Open {
    fn follow_monitor(&mut self) {
        if let Some(monitor) = self.window.current_monitor()
            && self.monitor != monitor.hmonitor()
        {
            self.monitor = monitor.hmonitor();
            self.present_delay = present_delay(monitor.refresh_rate_millihertz());
        }
    }

    fn beats(&self, vsync: &Vsync) {
        vsync.want(self.monitor, || self.output());
    }

    fn output(&self) -> Option<IDXGIOutput> {
        // On hybrid machines the swap chain can miss a display driven by the other card.
        let matches = |output: &IDXGIOutput| {
            // SAFETY: the description is copied from a live output.
            unsafe { output.GetDesc() }.is_ok_and(|desc| desc.Monitor.0 as isize == self.monitor)
        };
        // SAFETY: plain queries on live DXGI objects. Enumeration ends at the first error.
        unsafe {
            if let Ok(output) = self.screen.swap_chain.GetContainingOutput()
                && matches(&output)
            {
                return Some(output);
            }
            let adapters = (0..).map_while(|i| self.card.factory.EnumAdapters1(i).ok());
            for adapter in adapters {
                let mut outputs = (0..).map_while(|i| adapter.EnumOutputs(i).ok());
                if let Some(output) = outputs.find(&matches) {
                    return Some(output);
                }
            }
        }
        None
    }
}

struct Runner<A: App> {
    app: A,
    options: Options,
    fonts: Fonts,
    tweens: Tweens,
    scrolls: Scrolls,
    /// A handle that carries a part along a scrolling region is held (`Node::carry_in`).
    carrying: Option<Carried>,
    /// The popup window a tooltip shows in, while one shows (`tipwin`).
    popup: crate::tipwin::Popup,
    /// When the tooltip's wait or its time on show ends. It is handled without a frame.
    tip_at: Option<Instant>,
    proxy: EventLoopProxy<UserEvent>,
    open: Option<Open>,
    failed: Option<RunError>,
    tree: Option<Tree>,
    text_percent: u32,
    pointer: Option<sk::Point>,
    hovered: Option<Key>,
    pressed: Option<Key>,
    focused: Option<Key>,
    focus_visible: bool,
    active: bool,
    last_press: Option<(Instant, sk::Point)>,
    /// The last click on a control that takes double clicks: when, where, and which.
    last_click: Option<(Instant, sk::Point, Key)>,
    /// What the pointer has done on the titles it passed over (`tooltip`).
    tip: crate::tooltip::Tip,
    dirty: bool,
    commands: Vec<Command>,
    /// When each of the last frames was presented, for the record of a measurement.
    presented: Vec<Instant>,
    /// The frame record (`ORCA_DEV_FRAME_LOG`), when it was asked for.
    frame_log: Option<FrameLog>,
    /// When the swap chain's statistics are read once more for the record, after the last frame.
    stats_due: Option<Instant>,
    mods: Mods,
    closing: bool,
    /// When the next frame is due though nothing changes.
    wake_at: Option<Instant>,
    /// Whether the window's text input is on: a control that takes typing has the focus.
    typing: bool,
    /// The quick presses so far: when, where, how many.
    clicks: Option<(Instant, sk::Point, u8)>,
    /// Whether a frame has been presented yet.
    shown: bool,
    /// How far the card's warming has come (`warm_step`): none once it is done.
    warm: Option<usize>,
    /// How many initial steps draw an overlay before the screen crossings.
    overlays: usize,
    /// The screens the app asked to have warmed, laid out, still to be painted.
    warming: Vec<Tree>,
    /// Windows can report a nonzero icon size when minimized.
    minimized: bool,
    /// How the full window stood while the compact player is up.
    full: Option<FullWindow>,
    /// The beat moving frames are drawn on, once the window is open.
    vsync: Option<Vsync>,
    /// A frame was asked for and waits for the next beat.
    beat_pending: bool,
    /// When the beat the frame being drawn belongs to came.
    beat_at: Option<Instant>,
    /// Where the compact player was last put, if it was.
    last_compact: Option<PhysicalPosition<i32>>,
    /// The window on its way between the full size and the compact player's.
    glide: Option<(Glide, GlideEnd)>,
    /// A change to or from the compact player is done: the app is told with the next frame.
    arrived: bool,
    /// A change to the compact player that could not be done, to be told once.
    compact_failed: Option<(CompactAsk, String)>,
}

/// The full window's size, place and state, kept while it is the compact player.
#[derive(Clone, Copy, Debug)]
struct FullWindow {
    size: winit::dpi::PhysicalSize<u32>,
    at: PhysicalPosition<i32>,
    maximized: bool,
}

/// Windows text size is separate from display DPI. Read it on startup and
/// when returning from Settings, outside the animation loop.
fn windows_text_percent() -> u32 {
    use windows_gpu::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows_gpu::core::w;
    #[cfg(debug_assertions)]
    if let Some(percent) = std::env::var("ORCA_DEV_TEXT_PERCENT").ok().and_then(|s| s.parse().ok())
    {
        return percent;
    }
    let mut value = 100u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the destination and its length describe one live DWORD.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Accessibility"),
            w!("TextScaleFactor"),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut value).cast()),
            Some(&mut size),
        )
    };
    if read.is_ok() { value } else { 100 }
}

/// Enlarge text and its controls together, keeping the minimum layout
/// available. A small window can show more of the requested size as it grows.
fn content_scale(dpi: f32, size: (u32, u32), least: (f32, f32), percent: u32) -> f32 {
    let requested = dpi * (percent.clamp(100, 225) as f32 / 100.0);
    requested.min(size.0 as f32 / least.0).min(size.1 as f32 / least.1).max(dpi)
}

/// Whether the listener turned Windows' animation effects off (Settings, Accessibility, Visual
/// effects), which a page reads as `prefers-reduced-motion: reduce`. Read at every frame, so
/// a change applies at once.
pub fn animations_off() -> bool {
    use windows_gpu::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut on: i32 = 1;
    // SAFETY: the call writes one BOOL (four bytes) through the pointer, which is to a live
    // `i32` for the whole call.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && on == 0
}

/// Windows' lines to a wheel notch (`SPI_GETWHEELSCROLLLINES`, 3 by default), or `None` when
/// the listener chose a page for a notch (`WHEEL_PAGESCROLL`). Read at every turn, as Chromium
/// reads it.
fn wheel_lines() -> Option<u32> {
    use windows_gpu::Win32::UI::WindowsAndMessaging::{
        SPI_GETWHEELSCROLLLINES, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut lines: u32 = 3;
    // SAFETY: the call writes one UINT through the pointer, which is to a live `u32` for the
    // whole call.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETWHEELSCROLLLINES,
            0,
            Some(std::ptr::from_mut(&mut lines).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if read.is_err() {
        return Some(3);
    }
    // WHEEL_PAGESCROLL is UINT_MAX.
    if lines == u32::MAX { None } else { Some(lines) }
}

/// Opens the window and runs until it is closed. `ready` is handed a waker for other threads
/// once the loop runs.
pub fn run<A: App>(options: Options, app: A, ready: impl FnOnce(Waker)) -> Result<(), RunError> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build().map_err(RunError::Loop)?;
    let proxy = event_loop.create_proxy();
    ready(Waker(proxy.clone()));
    let mut runner = Runner {
        app,
        options,
        fonts: Fonts::new().map_err(RunError::Fonts)?,
        tweens: Tweens::default(),
        scrolls: Scrolls::default(),
        carrying: None,
        popup: crate::tipwin::Popup::default(),
        tip_at: None,
        proxy,
        open: None,
        failed: None,
        tree: None,
        text_percent: windows_text_percent(),
        pointer: None,
        hovered: None,
        pressed: None,
        focused: None,
        focus_visible: false,
        active: true,
        last_press: None,
        last_click: None,
        tip: crate::tooltip::Tip::default(),
        dirty: true,
        commands: Vec::new(),
        presented: Vec::new(),
        frame_log: FrameLog::from_env(),
        stats_due: None,
        mods: Mods::default(),
        closing: false,
        wake_at: None,
        typing: false,
        clicks: None,
        shown: false,
        warm: Some(0),
        overlays: 0,
        warming: Vec::new(),
        minimized: false,
        full: None,
        vsync: None,
        beat_pending: false,
        beat_at: None,
        last_compact: None,
        glide: None,
        arrived: false,
        compact_failed: None,
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    event_loop.run_app(&mut runner).map_err(RunError::Loop)?;
    match runner.failed {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

fn hwnd(window: &Window) -> Option<HWND> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as *mut _)),
        _ => None,
    }
}

/// WM_NCLBUTTONDOWN takes two signed screen coordinates packed into LPARAM.
/// In particular, a monitor to the left of the primary has negative x.
fn screen_point(x: i32, y: i32) -> isize {
    (u32::from(x as u16) | (u32::from(y as u16) << 16)) as isize
}

/// Hand caption and border drags to Windows. winit 0.30.13 posts the address
/// of a local POINTS instead of its value and ignores further drags until
/// WM_EXITSIZEMOVE, which never comes if the move did not start.
fn start_drag(window: &Window, edge: Option<ResizeDirection>) {
    use windows_gpu::Win32::Foundation::{LPARAM, POINT, WPARAM};
    use windows_gpu::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_gpu::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP,
        HTTOPLEFT, HTTOPRIGHT, PostMessageW, WM_NCLBUTTONDOWN,
    };
    let Some(handle) = hwnd(window) else { return };
    let part = match edge {
        None => HTCAPTION,
        Some(ResizeDirection::North) => HTTOP,
        Some(ResizeDirection::NorthEast) => HTTOPRIGHT,
        Some(ResizeDirection::East) => HTRIGHT,
        Some(ResizeDirection::SouthEast) => HTBOTTOMRIGHT,
        Some(ResizeDirection::South) => HTBOTTOM,
        Some(ResizeDirection::SouthWest) => HTBOTTOMLEFT,
        Some(ResizeDirection::West) => HTLEFT,
        Some(ResizeDirection::NorthWest) => HTTOPLEFT,
    };
    let mut point = POINT::default();
    // SAFETY: on the window thread, with a live window and writable POINT.
    // The posted message carries only values and outlives no borrowed data.
    unsafe {
        if let Err(error) = GetCursorPos(&mut point) {
            log_error(&format!("cursor position: {error}"));
            return;
        }
        let _ = ReleaseCapture();
        if let Err(error) = PostMessageW(
            Some(handle),
            WM_NCLBUTTONDOWN,
            WPARAM(part as usize),
            LPARAM(screen_point(point.x, point.y)),
        ) {
            log_error(&format!("window drag: {error}"));
        }
    }
}

#[test]
fn drag_coordinates_keep_both_signs_on_secondary_displays() {
    for (x, y) in [(-1234, 32), (1120, -575), (-1920, -1080), (0, 0)] {
        let packed = screen_point(x, y);
        assert_eq!((i32::from(packed as i16), i32::from((packed >> 16) as i16)), (x, y));
    }
}

/// Some Radeon drivers accept a multisampled target and submit its frames
/// successfully but resolve them to black. Draw a known shape before the
/// first window frame so a dark theme never counts as a graphics failure.
fn resolves_colour(surface: &mut sk::Surface) -> bool {
    let canvas = surface.canvas();
    canvas.clear(sk::Color::RED);
    let mut paint = sk::Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(sk::Color::GREEN);
    canvas.draw_circle((4.0, 4.0), 3.5, &paint);
    let info = sk::ImageInfo::new((8, 1), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    // Check the centre and a point outside the circle, away from its edge.
    let mut row = [0u8; 32];
    surface.read_pixels(&info, &mut row, 32, (1, 4))
        && row[12..16] == [0, 255, 0, 255]
        && row[28..32] == [255, 0, 0, 255]
}

/// Keep the working count for later resizes. Never repeat a failed probe
/// on every frame or expose the test colours to the swap chain.
fn drawing_surface(
    samples: &mut usize,
    first: bool,
    mut allocate: impl FnMut(usize) -> Option<sk::Surface>,
) -> Option<sk::Surface> {
    if *samples <= 1 {
        return allocate(*samples);
    }
    match allocate(*samples) {
        Some(surface) if !first => return Some(surface),
        Some(mut surface) => {
            if resolves_colour(&mut surface) {
                return Some(surface);
            }
            log_error("multisample colour check failed, retrying with one sample");
        }
        None => log_error("could not allocate a multisample surface, retrying with one sample"),
    }
    *samples = 1;
    allocate(1)
}

impl Screen {
    fn new(card: &mut Card, window: &Window) -> Result<Self, NoCard> {
        let size = window.inner_size();
        let (width, height) = (size.width.max(1), size.height.max(1));
        let handle = hwnd(window).ok_or_else(|| NoCard("the window has no handle".into()))?;
        let description = DXGI_SWAP_CHAIN_DESC1 {
            Width: width,
            Height: height,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: BUFFERS,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        // SAFETY: the queue and the window handle are alive; the description lives for the call.
        let swap_chain: IDXGISwapChain3 = unsafe {
            card.factory.CreateSwapChainForHwnd(&card.queue, handle, &description, None, None)
        }
        .and_then(|chain| chain.cast())
        .map_err(|e| NoCard(format!("no swap chain: {e}")))?;
        let mut screen = Self { swap_chain, buffers: Vec::new(), sampled: None, width, height };
        screen.wrap(card)?;
        Ok(screen)
    }

    /// Wraps the swap chain's buffers for Skia, and makes the sampled surface to match.
    fn wrap(&mut self, card: &mut Card) -> Result<(), NoCard> {
        self.buffers.clear();
        for index in 0..BUFFERS {
            // SAFETY: the index is below the number of buffers the chain has.
            let resource = unsafe { self.swap_chain.GetBuffer(index) }
                .map_err(|e| NoCard(format!("no buffer: {e}")))?;
            let target = sk::gpu::backend_render_targets::make_d3d(
                (self.width as i32, self.height as i32),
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
                &mut card.context,
                &target,
                sk::gpu::SurfaceOrigin::TopLeft,
                sk::ColorType::RGBA8888,
                None,
                Some(&surface_props()),
            )
            .ok_or_else(|| NoCard("a buffer could not be wrapped".into()))?;
            self.buffers.push(surface);
        }
        self.sampled = None;
        Ok(())
    }

    fn resize(
        &mut self,
        card: &mut Card,
        width: u32,
        height: u32,
        mut log: Option<&mut FrameLog>,
    ) -> Result<(), NoCard> {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) == (self.width, self.height) {
            return Ok(());
        }
        // Resize can run between frames. Keep its cost visible in the same trace as Present.
        if let Some(log) = &mut log {
            log.note("resize-start");
        }
        // The buffers are given back before the chain can be resized, and the card has to be
        // done with them.
        self.buffers.clear();
        self.sampled = None;
        // A failure here leaves the old frame on screen; the resize goes on all the same.
        if card.context.flush_submit_and_sync_cpu().is_err() {
            log_error(&card.failure("could not finish drawing before resize").to_string());
        }
        if let Some(log) = &mut log {
            log.note("resize-buffers");
        }
        // SAFETY: no reference to the old buffers is left.
        unsafe {
            self.swap_chain.ResizeBuffers(
                BUFFERS,
                width,
                height,
                DXGI_FORMAT_R8G8B8A8_UNORM,
                DXGI_SWAP_CHAIN_FLAG(0),
            )
        }
        .map_err(|e| NoCard(format!("the buffers could not be resized: {e}")))?;
        if let Some(log) = log {
            log.note("resize-wrap");
        }
        self.width = width;
        self.height = height;
        self.wrap(card)
    }
}

impl<A: App> Runner<A> {
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), RunError> {
        let (width, height) = self.options.size;
        let mut attributes = WindowAttributes::default()
            .with_title(self.options.title.clone())
            .with_decorations(false)
            .with_resizable(self.options.resizable)
            .with_inner_size(LogicalSize::new(f64::from(width), f64::from(height)))
            .with_min_inner_size(LogicalSize::new(
                f64::from(self.options.min_size.0),
                f64::from(self.options.min_size.1),
            ))
            // Shown once the first frame is drawn, so it never opens blank.
            .with_visible(false);
        // Without a Windows frame, Windows 11 draws square corners and no shadow. 2.5.6's
        // window (WebView2 in a frameless Tauri window) had both: the corners are asked for by
        // name, the shadow by `shadow` below. Not winit's `with_undecorated_shadow`: it moves
        // the client area a pixel down, and Windows then shows 740 rows in 739, which blurs
        // the whole window.
        #[cfg(windows)]
        {
            use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
            attributes = attributes.with_corner_preference(CornerPreference::Round);
        }
        if let Some((x, y)) = self.options.at {
            attributes = attributes.with_position(LogicalPosition::new(x, y));
        }
        if let Some((pixels, w, h)) = &self.options.icon
            && let Ok(icon) = winit::window::Icon::from_rgba(pixels.clone(), *w, *h)
        {
            attributes = attributes.with_window_icon(Some(icon));
        }
        let window = event_loop
            .create_window(attributes)
            .map_err(|e| RunError::Card(NoCard(e.to_string())))?;
        shadow(&window);
        if let Some(handle) = hwnd(&window) {
            crate::placement::watch(handle);
        }
        let access = Adapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone());
        let mut card = Card::new().map_err(RunError::Card)?;
        if std::env::var("ORCA_SAMPLES").as_deref() == Ok("1") {
            self.options.samples = 1;
        }
        let screen = Screen::new(&mut card, &window).map_err(RunError::Card)?;
        log::info!(target: "orca::graphics", "{} at {}x{}", card.name, screen.width, screen.height);
        let mut open =
            Open { window, monitor: 0, present_delay: PRESENT_AFTER_BEAT, card, screen, access };
        open.follow_monitor();
        self.open = Some(open);
        let proxy = self.proxy.clone();
        self.vsync = Vsync::start(move || {
            let _ = proxy.send_event(UserEvent::Beat);
        });
        let displays: Vec<(u32, u32)> = event_loop
            .available_monitors()
            .map(|monitor| (monitor.size().width, monitor.size().height))
            .collect();
        self.app.created(&displays);
        self.draw().map_err(RunError::Card)?;
        self.warm_step();
        if let Some(open) = &self.open {
            open.window.set_visible(true);
        }
        self.app.presented();
        Ok(())
    }

    fn scale(&self) -> f32 {
        self.open.as_ref().map_or(1.0, |open| {
            let dpi = open.window.scale_factor() as f32;
            if self.full.is_some() || self.glide.is_some() {
                return dpi;
            }
            content_scale(
                dpi,
                (open.screen.width, open.screen.height),
                self.options.min_size,
                self.text_percent,
            )
        })
    }

    fn logical_size(&self) -> (f32, f32) {
        let scale = self.scale();
        self.open.as_ref().map_or(self.options.size, |open| {
            (open.screen.width as f32 / scale, open.screen.height as f32 / scale)
        })
    }

    /// Hands a screen its frame for one call.
    fn with_frame<R>(&mut self, call: impl FnOnce(&mut A, &mut Frame) -> R) -> R {
        let size = self.logical_size();
        let scale = self.scale();
        let maximized = self.open.as_ref().is_some_and(|open| open.window.is_maximized());
        let mut frame = Frame {
            fonts: &self.fonts,
            tweens: &mut self.tweens,
            size,
            scale,
            hovered: self.hovered,
            pressed: self.pressed,
            focused: self.focused,
            focus_visible: self.focus_visible,
            active: self.active,
            maximized,
            shift: self.mods.shift,
            scrolls: Some(&self.scrolls),
            held_scrolls: Vec::new(),
            commands: &mut self.commands,
        };
        call(&mut self.app, &mut frame)
    }

    fn send(&mut self, event: Event) {
        self.with_frame(|app, frame| app.event(event, frame));
        self.dirty = true;
        self.run_commands();
        self.request();
    }

    fn run_commands(&mut self) {
        let commands = std::mem::take(&mut self.commands);
        let Some(open) = &self.open else { return };
        let mut copy_failed = false;
        for command in commands {
            match command {
                Command::Minimize => open.window.set_minimized(true),
                Command::ToggleMaximize => open.window.set_maximized(!open.window.is_maximized()),
                Command::Close => self.closing = true,
                Command::Focus(key) => {
                    self.focused = Some(key);
                    self.focus_visible = true;
                }
                Command::FocusQuiet(key) => {
                    self.focused = Some(key);
                    self.focus_visible = false;
                }
                Command::Blur => self.focused = None,
                Command::ScrollTo(key, offset) => {
                    self.scrolls.to(key, offset, scroll::How::Precise, f32::MAX, Instant::now());
                }
                Command::WakeAt(at) => {
                    self.wake_at = Some(self.wake_at.map_or(at, |was| was.min(at)));
                }
                Command::TypingAt(rect) => {
                    let scale = f64::from(self.scale());
                    open.window.set_ime_cursor_area(
                        winit::dpi::PhysicalPosition::new(
                            f64::from(rect.left) * scale,
                            f64::from(rect.top) * scale,
                        ),
                        winit::dpi::PhysicalSize::new(
                            f64::from(rect.width()) * scale,
                            f64::from(rect.height()) * scale,
                        ),
                    );
                }
                Command::Copy(text) => copy_failed |= !crate::clip::put(&text),
                Command::Hide => open.window.set_visible(false),
                Command::Show => bring_forward(&open.window),
                Command::Exit => self.closing = true,
                Command::Compact { on, on_top, size, least } => {
                    // The window glides unless Windows' animation effects are off.
                    let ask = match (on, self.full.is_some()) {
                        (false, _) => CompactAsk::Full,
                        (true, true) => CompactAsk::OnTop,
                        (true, false) => CompactAsk::Open,
                    };
                    match compact_window(
                        &open.window,
                        on,
                        on_top,
                        size,
                        least,
                        !animations_off(),
                        &mut self.full,
                        &mut self.last_compact,
                    ) {
                        Ok(glide) => {
                            self.glide = glide;
                            self.arrived = self.glide.is_none();
                        }
                        Err(why) => {
                            self.glide = None;
                            self.compact_failed = Some((ask, why));
                        }
                    }
                }
            }
        }
        if let Some((what, why)) = self.compact_failed.take() {
            self.send(Event::CompactFailed { what, why });
        } else if std::mem::take(&mut self.arrived) {
            self.send(Event::Compacted);
        }
        // The program is told once, after the rest, that a copy did not reach the clipboard.
        if copy_failed {
            self.send(Event::CopyFailed);
        }
    }

    /// Takes one step of the window's glide, on the frame being drawn: the window is put where
    /// the curve says it is at this moment, and where it arrives the change is finished and the
    /// app told.
    fn step_glide(&mut self) {
        let Some((glide, end)) = self.glide else { return };
        let Some(open) = &self.open else { return };
        let (to, done) = glide.step(Instant::now(), self.tweens.reduced);
        place_box(&open.window, to);
        if !done {
            return;
        }
        finish_glide(&open.window, end);
        self.glide = None;
        self.send(Event::Compacted);
    }

    /// Asks for a frame. With the beat running it is drawn at the display's next refresh, as
    /// Chromium draws a page's frame at its next BeginFrame: a change that comes between two
    /// refreshes (a pointer move, an engine wake) then never adds a second frame to one
    /// refresh, which held the next frame back and showed as a stutter (2026-12-17, row drag).
    fn request(&mut self) {
        if self.minimized {
            return;
        }
        let Some(open) = &self.open else { return };
        match &self.vsync {
            Some(vsync) => {
                self.beat_pending = true;
                open.beats(vsync);
            }
            None => open.window.request_redraw(),
        }
    }

    /// Builds the frame, lays it out and draws it.
    fn redraw(&mut self) {
        // A beat already in flight can arrive after minimization. Keep the full buffers.
        if self.minimized {
            return;
        }
        if let Err(error) = self.draw() {
            self.dirty = false;
            self.beat_pending = false;
            self.beat_at = None;
            if let Some(vsync) = &self.vsync {
                vsync.stop();
            }
            log_error(&error.to_string());
        }
    }

    fn draw(&mut self) -> Result<(), NoCard> {
        let began = self.frame_log.as_ref().map(|_| frame_log::now());
        self.tweens.reduced = animations_off();
        self.step_glide();
        // The buffers follow the window's real size before anything is drawn: a window that
        // was just moved to a display of another scale would otherwise show one frame
        // stretched.
        if let Some(open) = &mut self.open {
            let size = open.window.inner_size();
            if (size.width.max(1), size.height.max(1)) != (open.screen.width, open.screen.height)
                && let Err(error) = open.screen.resize(
                    &mut open.card,
                    size.width,
                    size.height,
                    self.frame_log.as_mut(),
                )
            {
                log_error(&error.to_string());
            }
        }
        let now = Instant::now();
        self.tweens.frame(now);
        self.scrolls.reduced = self.tweens.reduced;
        self.scrolls.begin(now);
        self.carry_along(now);
        let node = self.with_frame(|app, frame| app.view(frame));
        let viewed = began.map(|_| frame_log::now());
        self.run_commands();
        let (width, height) = self.logical_size();
        let scale = self.scale();
        let mut tree = match Tree::new(node) {
            Ok(mut tree) => match tree.layout(&self.fonts, width, height) {
                Ok(()) => {
                    let scrolls = &mut self.scrolls;
                    tree.scroll_to(|key, max| scrolls.frame(key, max, now));
                    tree
                }
                Err(error) => {
                    return Err(NoCard(format!("layout: {error}")));
                }
            },
            Err(error) => {
                return Err(NoCard(format!("tree: {error}")));
            }
        };
        let laid = began.map(|_| frame_log::now());
        // What lies under a still pointer changes when a list scrolls under it: the control
        // there is found again, as a browser does after a scroll, and one more frame shows it.
        let mut rehovered = false;
        if self.scrolls.changed()
            && let Some(point) = self.pointer
        {
            let under = if self.edge(point).is_some() { None } else { tree.hit(point).key };
            if under != self.hovered {
                self.hovered = under;
                rehovered = true;
            }
        }
        let Some(open) = &mut self.open else { return Ok(()) };
        let (w, h) = (open.screen.width as i32, open.screen.height as i32);
        if open.screen.sampled.is_none() {
            let info =
                sk::ImageInfo::new((w, h), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
            open.screen.sampled =
                drawing_surface(&mut self.options.samples, !self.shown, |samples| {
                    sk::gpu::surfaces::render_target(
                        &mut open.card.context,
                        sk::gpu::Budgeted::Yes,
                        &info,
                        samples,
                        sk::gpu::SurfaceOrigin::TopLeft,
                        Some(&surface_props()),
                        false,
                        None,
                    )
                });
            if !self.shown {
                log::info!(target: "orca::graphics", "samples per pixel: {}", self.options.samples);
            }
        }
        let sampled = open.screen.sampled.as_mut().ok_or_else(|| {
            NoCard(format!("{} could not allocate a {w}x{h} drawing surface", open.card.name))
        })?;
        {
            let canvas = sampled.canvas();
            canvas.clear(sk::Color::TRANSPARENT);
            canvas.save();
            canvas.scale((scale, scale));
            tree.set_samples(self.options.samples);
            let painted = tree.paint(canvas);
            canvas.restore();
            painted.map_err(|error| NoCard(format!("paint: {error}")))?;
        }
        let painted = began.map(|_| frame_log::now());
        let image = sampled.image_snapshot();
        // SAFETY: a plain COM call.
        let index = unsafe { open.screen.swap_chain.GetCurrentBackBufferIndex() } as usize;
        let buffer = open
            .screen
            .buffers
            .get_mut(index)
            .ok_or_else(|| NoCard(format!("missing buffer {index}")))?;
        buffer.canvas().draw_image(&image, (0.0, 0.0), None);
        // The default Skia flush uses NoAccess. Only Present asks the D3D
        // backend to transition this swap chain resource out of RENDER_TARGET.
        let flushed = open.card.context.flush_surface_with_access(
            buffer,
            sk::surfaces::BackendSurfaceAccess::Present,
            &sk::gpu::FlushInfo::default(),
        );
        let submitted = open.card.context.submit(sk::gpu::SyncCpu::No);
        flushed.map_err(|error| open.card.failure(&format!("flush: {error:?}")))?;
        if !submitted {
            return Err(open.card.failure("could not submit the frame"));
        }
        let submitted = began.map(|_| frame_log::now());
        // SAFETY: a plain COM call. Zero: hand the frame over without waiting for a refresh;
        // the compositor shows the newest at its next one, and moving frames are paced by the
        // display's beat (`vsync`), as Chromium paces WebView2's. Without a beat thread the
        // refresh paces them through Present, as before.
        let interval = u32::from(self.vsync.is_none());
        // A frame drawn on a beat is handed over at the same point after every refresh, so
        // the compositor receives one frame a refresh, evenly, however long this one took to
        // draw. It takes the frame at its next refresh either way, so nothing shows later.
        if let Some(at) = self.beat_at.take() {
            let hold = (at + open.present_delay).saturating_duration_since(Instant::now());
            if !hold.is_zero() {
                std::thread::sleep(hold);
            }
        }
        unsafe { open.screen.swap_chain.Present(interval, DXGI_PRESENT::default()) }
            .ok()
            .map_err(|error| open.card.failure(&format!("Present: {error}")))?;
        let returned = began.map(|_| frame_log::now());
        self.presented.push(Instant::now());
        self.shown = true;
        if self.presented.len() > 4096 {
            self.presented.drain(..2048);
        }
        // What a screen reader sees follows the frame.
        let controls = tree.controls();
        let focus = self.focused;
        // The notes (boxes with words and no key) are looked for only while a reader runs.
        open.access.update_if_active(|| access_tree(&controls, &tree.notes(), focus, scale));
        self.tree = Some(tree);
        self.dirty = false;
        let more =
            self.tweens.moving() || self.scrolls.moving() || rehovered || self.glide.is_some();
        match &self.vsync {
            Some(vsync) if more || self.beat_pending => open.beats(vsync),
            Some(vsync) => vsync.stop(),
            None if more => open.window.request_redraw(),
            None => {}
        }
        if let (Some(log), Some(start), Some(end), Some(ret)) =
            (&mut self.frame_log, began, submitted, returned)
        {
            let swap_chain = &open.screen.swap_chain;
            // SAFETY: a plain COM call.
            let id = unsafe { swap_chain.GetLastPresentCount() }.unwrap_or(0);
            let parts = [viewed.unwrap_or(start), laid.unwrap_or(start), painted.unwrap_or(start)];
            log.frame(&Timing {
                id,
                start,
                end,
                ret,
                parts,
                more,
                shown: frame_log::shown(swap_chain),
            });
            self.stats_due = Some(Instant::now() + Duration::from_millis(60));
        }
        self.follow_typing();
        Ok(())
    }

    /// Builds on the card, between frames and out of sight, what the first screen change would
    /// otherwise build in the middle of a frame: the layers that fade and blur a screen, at each
    /// blur the crossing steps through. One step a turn of the loop, so that a press is never
    /// left waiting for more than one of them.
    fn warm_step(&mut self) {
        // Restore the visible screen off-screen after the overlays. Its first
        // plain draw can still compile a pipeline. Then rehearse its crossing.
        const SCREEN: [(f32, f32); 9] = [
            (1.0, 0.0),
            (0.6, 0.0),
            (0.6, 2.0),
            (0.6, 1.6),
            (0.6, 1.2),
            (0.6, 0.9),
            (0.6, 0.6),
            (0.6, 0.3),
            (0.6, 0.1),
        ];
        let Some(step) = self.warm else { return };
        let build = self.overlays + SCREEN.len();
        if step == 0 || step == build {
            // The screens the app has, laid out here at the size of the window.
            // Built with tweens of their own, so that nothing of them is left in the window's.
            let (width, height) = self.logical_size();
            let (scale, mut tweens, mut commands) = (self.scale(), Tweens::default(), Vec::new());
            let nodes = {
                let mut frame =
                    Frame::still(&self.fonts, &mut tweens, (width, height), scale, &mut commands);
                if step == 0 { self.app.warm_first(&mut frame) } else { self.app.warm(&mut frame) }
            };
            self.warming.clear();
            for node in nodes {
                if let Ok(mut tree) = Tree::new(node)
                    && tree.layout(&self.fonts, width, height).is_ok()
                {
                    self.warming.push(tree);
                }
            }
            if step == 0 {
                self.overlays = self.warming.len();
            } else {
                self.warm = Some(step + 1);
                return;
            }
        }
        let first = self.overlays + SCREEN.len() + 1;
        let scale = self.scale();
        let Some(open) = &mut self.open else { return };
        if open.screen.sampled.is_none() || (step >= first + 2 * self.warming.len()) {
            self.warm = None;
            self.warming = Vec::new();
            return;
        }
        let began = self.frame_log.as_ref().map(|_| frame_log::now());
        // Each screen is painted as it is, then as it is while it fades and clears.
        let (tree, opacity, blur) = if step < self.overlays {
            (&mut self.warming[step], 1.0, 0.0)
        } else if step < first - 1 {
            let Some(tree) = &mut self.tree else { return };
            let (opacity, blur) = SCREEN[step - self.overlays];
            (tree, opacity, blur)
        } else {
            let at = (step - first) / 2;
            let Some(tree) = self.warming.get_mut(at) else { return };
            if (step - first).is_multiple_of(2) { (tree, 1.0, 0.0) } else { (tree, 0.6, 1.0) }
        };
        if let Some(sampled) = &mut open.screen.sampled {
            let canvas = sampled.canvas();
            canvas.clear(sk::Color::TRANSPARENT);
            canvas.save();
            canvas.scale((scale, scale));
            tree.set_samples(self.options.samples);
            if opacity < 1.0 {
                let _ = tree.paint_crossing(canvas, opacity, blur);
            } else {
                let _ = tree.paint(canvas);
            }
            canvas.restore();
            if let Some(log) = &mut self.frame_log {
                log.note("warm-painted");
            }
            if open.card.context.flush_and_submit_surface(sampled, None).is_err() {
                log_error(&open.card.failure("could not submit the warm-up frame").to_string());
                self.warm = None;
                self.warming.clear();
                return;
            }
        }
        if let (Some(log), Some(began)) = (&mut self.frame_log, began) {
            log.warm(step, began, frame_log::now());
        }
        self.warm = Some(step + 1);
    }

    /// Brings the tooltip's popup in line with what `tip` says: up when it shows, gone when it
    /// does not, and the next time it has to be looked at is kept for the event loop.
    fn sync_tip(&mut self) {
        self.tip_at = self.tip.wake();
        match self.tip.showing() {
            Some((text, anchor)) if !self.popup.shown() => {
                let Some(open) = &self.open else { return };
                let scale = self.scale();
                let origin = open.window.inner_position().unwrap_or_default();
                let pointer = (
                    origin.x + (anchor.x * scale).round() as i32,
                    origin.y + (anchor.y * scale).round() as i32,
                );
                self.popup.show(&self.fonts, text, pointer, scale);
            }
            None if self.popup.shown() => self.popup.hide(),
            _ => {}
        }
    }

    fn pointer_moved(&mut self, position: PhysicalPosition<f64>) {
        let scale = self.scale();
        let point = sk::Point::new(position.x as f32 / scale, position.y as f32 / scale);
        self.pointer = Some(point);
        let hit = self.hit(point);
        let edge = self.edge(point);
        // The tooltip follows what is under the pointer. It is a window of its own, so no
        // frame of this one is asked for, neither when it comes nor when it goes.
        let title = self.tree.as_ref().and_then(|tree| tree.title_at(point));
        self.tip.moved(Instant::now(), point, title.as_deref(), self.pressed.is_some());
        self.sync_tip();
        if let Some(open) = &self.open {
            open.window.set_cursor(match edge {
                Some(ResizeDirection::East | ResizeDirection::West) => CursorIcon::EwResize,
                Some(ResizeDirection::North | ResizeDirection::South) => CursorIcon::NsResize,
                Some(ResizeDirection::NorthEast | ResizeDirection::SouthWest) => {
                    CursorIcon::NeswResize
                }
                Some(ResizeDirection::NorthWest | ResizeDirection::SouthEast) => {
                    CursorIcon::NwseResize
                }
                None => CursorIcon::Default,
            });
        }
        if let Some(key) = self.pressed
            && let Some(control) = self.control(key).filter(|c| c.carry)
        {
            let scroll = self.carry_scroll(&control);
            self.send(Event::Carry {
                key,
                at: point,
                rect: control.rect,
                scroll,
                phase: Carrying::Moved,
            });
        } else if let Some(key) = self.pressed
            && let Some(control) = self.control(key).filter(|c| c.editable || c.slider)
        {
            if control.slider {
                self.send(Event::Slide { key, at: travel(&control, point), last: false });
            } else {
                let at = sk::Point::new(point.x - control.rect.left, point.y - control.rect.top);
                self.send(Event::Drag { key, at });
            }
        }
        let hovered = if edge.is_some() { None } else { hit.key };
        if hovered != self.hovered {
            self.hovered = hovered;
            self.dirty = true;
            self.request();
        }
    }

    /// How far the region a handle's part lies in is scrolled now.
    fn carry_scroll(&self, control: &Control) -> f32 {
        control.carry_in.map_or(0.0, |region| self.scrolls.offset(region))
    }

    /// While a handle is held, a list that its part lies in moves along when the pointer rests
    /// near the list's top or bottom edge, at the speed `scroll::edge_speed` gives, by the time
    /// since the last frame of it (at most 50 ms). The screen is told with a `Moved` that
    /// carries the new offset, and frames follow for as long as the list can go on.
    fn carry_along(&mut self, now: Instant) {
        let Some(mut carried) = self.carrying else { return };
        let (Some(point), Some(tree)) = (self.pointer, self.tree.as_ref()) else { return };
        let Some(region) = tree.regions().into_iter().find(|region| region.key == carried.region)
        else {
            return;
        };
        let speed = scroll::edge_speed(region.rect.top, region.rect.bottom, point.y);
        let here = self.scrolls.offset(region.key);
        let room = if speed < 0.0 { here > 0.0 } else { speed > 0.0 && here < region.max };
        if !room {
            carried.last = None;
            self.carrying = Some(carried);
            return;
        }
        self.scrolls.keep_moving();
        let step = carried.last.map_or(0.0, |last| {
            now.saturating_duration_since(last).as_secs_f64().min(scroll::EDGE_STEP)
        });
        carried.last = Some(now);
        self.carrying = Some(carried);
        let to = here + speed * step as f32;
        if to == here {
            return;
        }
        self.scrolls.to(region.key, to, How::Precise, region.max, now);
        let Some(control) = self.control(carried.key) else { return };
        let scroll = self.scrolls.offset(region.key);
        self.with_frame(|app, frame| {
            app.event(
                Event::Carry {
                    key: carried.key,
                    at: point,
                    rect: control.rect,
                    scroll,
                    phase: Carrying::Moved,
                },
                frame,
            );
        });
        self.run_commands();
    }

    fn control(&self, key: Key) -> Option<Control> {
        self.tree.as_ref()?.controls().into_iter().find(|c| c.key == key)
    }

    fn hit(&self, point: sk::Point) -> Hit {
        self.tree.as_ref().map(|tree| tree.hit(point)).unwrap_or_default()
    }

    /// The edge of the window a press would resize from, within 6 pixels of it.
    fn edge(&self, point: sk::Point) -> Option<ResizeDirection> {
        let open = self.open.as_ref()?;
        if !self.options.resizable || self.full.is_some() || open.window.is_maximized() {
            return None;
        }
        let (width, height) = self.logical_size();
        const BAND: f32 = 6.0;
        let (west, east) = (point.x < BAND, point.x >= width - BAND);
        let (north, south) = (point.y < BAND, point.y >= height - BAND);
        match (north, south, west, east) {
            (true, _, true, _) => Some(ResizeDirection::NorthWest),
            (true, _, _, true) => Some(ResizeDirection::NorthEast),
            (_, true, true, _) => Some(ResizeDirection::SouthWest),
            (_, true, _, true) => Some(ResizeDirection::SouthEast),
            (true, ..) => Some(ResizeDirection::North),
            (_, true, ..) => Some(ResizeDirection::South),
            (_, _, true, _) => Some(ResizeDirection::West),
            (_, _, _, true) => Some(ResizeDirection::East),
            _ => None,
        }
    }

    fn mouse(&mut self, state: ElementState, button: MouseButton) {
        if button != MouseButton::Left {
            return;
        }
        let Some(point) = self.pointer else { return };
        match state {
            ElementState::Pressed => {
                if let Some(direction) = self.edge(point) {
                    if let Some(open) = &self.open {
                        start_drag(&open.window, Some(direction));
                    }
                    return;
                }
                let hit = self.hit(point);
                self.send(Event::PointerDown(hit.key));
                self.focus_visible = false;
                self.tip.pressed();
                self.sync_tip();
                if let Some(key) = hit.key {
                    self.pressed = Some(key);
                    self.focused = Some(key);
                    self.dirty = true;
                    if let Some(control) = self.control(key).filter(|c| c.slider) {
                        self.send(Event::Slide { key, at: travel(&control, point), last: false });
                    } else if let Some(control) = self.control(key).filter(|c| c.carry) {
                        self.focused = None;
                        self.carrying =
                            control.carry_in.map(|region| Carried { key, region, last: None });
                        let scroll = self.carry_scroll(&control);
                        self.send(Event::Carry {
                            key,
                            at: point,
                            rect: control.rect,
                            scroll,
                            phase: Carrying::Taken,
                        });
                        // The list is carried along from the first frame on, if the pointer
                        // rests in an edge zone.
                        self.request();
                    } else if let Some(control) = self.control(key).filter(|c| c.editable) {
                        // A field shows its focus however it was given (`:focus-visible`).
                        self.focus_visible = true;
                        let now = Instant::now();
                        let clicks = match self.clicks {
                            Some((at, place, n))
                                if now.duration_since(at) < Duration::from_millis(500)
                                    && (place.x - point.x).abs() < 4.0
                                    && (place.y - point.y).abs() < 4.0 =>
                            {
                                n % 3 + 1
                            }
                            _ => 1,
                        };
                        self.clicks = Some((now, point, clicks));
                        let at =
                            sk::Point::new(point.x - control.rect.left, point.y - control.rect.top);
                        self.send(Event::Press { key, at, clicks });
                    } else {
                        self.request();
                    }
                } else if hit.drag {
                    let now = Instant::now();
                    let double = self.last_press.is_some_and(|(at, place)| {
                        now.duration_since(at) < Duration::from_millis(500)
                            && (place.x - point.x).abs() < 4.0
                            && (place.y - point.y).abs() < 4.0
                    });
                    self.last_press = Some((now, point));
                    if let Some(open) = &self.open {
                        if double && self.full.is_none() && self.options.resizable {
                            open.window.set_maximized(!open.window.is_maximized());
                            self.last_press = None;
                        } else {
                            start_drag(&open.window, None);
                        }
                    }
                }
                if hit.key.is_none() && !hit.over_top && self.app.dismissable() {
                    self.send(Event::Away);
                }
            }
            ElementState::Released => {
                let pressed = self.pressed.take();
                let over = self.hit(point).key;
                self.dirty = true;
                if let Some(key) = pressed
                    && let Some(control) = self.control(key).filter(|c| c.slider)
                {
                    self.send(Event::Slide { key, at: travel(&control, point), last: true });
                } else if let Some(key) = pressed
                    && let Some(control) = self.control(key).filter(|c| c.carry)
                {
                    let scroll = self.carry_scroll(&control);
                    self.carrying = None;
                    self.send(Event::Carry {
                        key,
                        at: point,
                        rect: control.rect,
                        scroll,
                        phase: Carrying::Dropped,
                    });
                } else if let Some(key) = pressed
                    && over == Some(key)
                    && self.control(key).is_some_and(|c| c.double)
                {
                    // A press and release does nothing; the second of two quick ones is told.
                    let now = Instant::now();
                    let twice = self.last_click.is_some_and(|(at, place, was)| {
                        was == key
                            && now.duration_since(at) < Duration::from_millis(500)
                            && (place.x - point.x).abs() < 4.0
                            && (place.y - point.y).abs() < 4.0
                    });
                    if twice {
                        self.last_click = None;
                        self.send(Event::Double(key));
                    } else {
                        self.last_click = Some((now, point, key));
                        self.request();
                    }
                } else if let Some(key) = pressed
                    && over == Some(key)
                {
                    self.send(Event::Activate(key));
                } else {
                    self.request();
                }
            }
        }
    }

    fn keyboard(&mut self, key: Pressed, text: Option<String>) {
        // Escape lets go of a part carried along a list, and goes no further (the page stops
        // it too). The release that follows drops nothing.
        if matches!(key, Pressed::Named(NamedKey::Escape))
            && let Some(carried) = self.carrying.take()
            && let Some(control) = self.control(carried.key)
        {
            self.pressed = None;
            let scroll = self.carry_scroll(&control);
            let at = self.pointer.unwrap_or_default();
            self.send(Event::Carry {
                key: carried.key,
                at,
                rect: control.rect,
                scroll,
                phase: Carrying::Cancelled,
            });
            self.dirty = true;
            self.request();
            return;
        }
        let controls: Vec<Control> = self.tree.as_ref().map(Tree::controls).unwrap_or_default();
        let controls: Vec<Control> =
            controls.into_iter().filter(|c| !c.disabled && (!c.carry || c.tab)).collect();
        let mods = self.mods;
        let editing = self
            .focused
            .and_then(|f| controls.iter().find(|c| c.key == f))
            .is_some_and(|c| c.editable);
        let sliding = self
            .focused
            .and_then(|f| controls.iter().find(|c| c.key == f))
            .is_some_and(|c| c.slider);
        // The arrows walk the focus along the rows of a list, as the page's rows do, and the
        // browser brings the row into view. At the first and the last they scroll.
        if let Pressed::Named(named @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) = &key
            && !mods.alt
            && let Some(at) = self.focused.and_then(|f| controls.iter().position(|c| c.key == f))
            && controls[at].walks
        {
            let down = *named == NamedKey::ArrowDown;
            let walkers: Vec<&Control> = controls.iter().filter(|c| c.walks).collect();
            let here = walkers.iter().position(|c| c.key == controls[at].key);
            let to = here.and_then(|here| {
                if down {
                    walkers.get(here + 1)
                } else {
                    here.checked_sub(1).and_then(|i| walkers.get(i))
                }
            });
            if let Some(to) = to {
                let target = to.key;
                self.focused = Some(target);
                self.focus_visible = true;
                self.reveal(target);
                self.dirty = true;
                self.request();
                return;
            }
        }
        if !editing
            && !sliding
            && !mods.ctrl
            && !mods.alt
            && !mods.shift
            && self.scroll_by_key(&key)
        {
            return;
        }
        match &key {
            Pressed::Named(NamedKey::Tab) if !controls.is_empty() && !mods.ctrl && !mods.alt => {
                // A control that takes the focus by command only is passed by; when the focus is
                // on one, Tab goes on from where it stands in the order.
                let mut controls: Vec<Control> = controls.clone();
                let here = self.focused;
                controls.retain(|c| !c.untab || Some(c.key) == here);
                let at = here.and_then(|focused| controls.iter().position(|c| c.key == focused));
                let next = match (at, mods.shift) {
                    (None, false) => 0,
                    (None, true) => controls.len() - 1,
                    (Some(at), false) => (at + 1) % controls.len(),
                    (Some(at), true) => (at + controls.len() - 1) % controls.len(),
                };
                self.focused = Some(controls[next].key);
                self.focus_visible = true;
                self.reveal(controls[next].key);
                self.dirty = true;
                self.request();
            }
            Pressed::Named(NamedKey::Enter | NamedKey::Space)
                if self.focused.is_some() && !editing =>
            {
                if let Some(key) = self.focused {
                    self.focus_visible = true;
                    self.send(Event::Activate(key));
                }
            }
            _ => self.send(Event::Key { key, text, mods }),
        }
    }

    /// Scrolls the region a control lies in as far as a browser does to show a control that
    /// took the focus (`scroll::reveal_delta`), at once.
    fn reveal(&mut self, key: Key) {
        let Some(tree) = &self.tree else { return };
        let Some(control) = tree.controls().into_iter().find(|c| c.key == key) else { return };
        let Some(region) = control.region else { return };
        let Some(region) = tree.regions().into_iter().find(|r| r.key == region) else { return };
        let delta = scroll::reveal_delta(
            control.rect.top,
            control.rect.bottom,
            region.rect.top,
            region.rect.bottom,
        );
        if delta != 0.0 {
            self.scrolls.by(region.key, delta, How::Precise, region.max, Instant::now());
        }
    }

    /// The scrolling region a key scrolls: the innermost that can move the way the key asks,
    /// holding the control that has the focus, or else the one under the pointer.
    fn region_for(&self, down: bool) -> Option<crate::tree::Region> {
        let tree = self.tree.as_ref()?;
        let anchor = self
            .focused
            .and_then(|key| tree.controls().into_iter().find(|c| c.key == key))
            .map(|c| sk::Point::new(c.rect.center_x(), c.rect.center_y()))
            .or(self.pointer)?;
        tree.regions().into_iter().rev().find(|region| {
            let (y, x) = (anchor.y, anchor.x);
            within(region.rect, sk::Point::new(x, y))
                && region.max > 0.0
                && if down {
                    self.scrolls.target(region.key) < region.max
                } else {
                    self.scrolls.target(region.key) > 0.0
                }
        })
    }

    /// PageUp, PageDown, Home, End and the up and down arrows scroll a region, as in a page.
    /// Returns whether the key was used.
    fn scroll_by_key(&mut self, key: &Pressed) -> bool {
        let Pressed::Named(named) = key else { return false };
        let down = match named {
            NamedKey::PageDown | NamedKey::End | NamedKey::ArrowDown => true,
            NamedKey::PageUp | NamedKey::Home | NamedKey::ArrowUp => false,
            _ => return false,
        };
        let Some(region) = self.region_for(down) else { return false };
        let view = region.rect.height();
        let now = Instant::now();
        let sign = if down { 1.0 } else { -1.0 };
        match named {
            NamedKey::PageDown | NamedKey::PageUp => self.scrolls.by(
                region.key,
                sign * scroll::page_step(view),
                How::Keyboard,
                region.max,
                now,
            ),
            NamedKey::Home => self.scrolls.to(region.key, 0.0, How::Keyboard, region.max, now),
            NamedKey::End => {
                self.scrolls.to(region.key, region.max, How::Keyboard, region.max, now)
            }
            _ => self.scrolls.by(
                region.key,
                sign * scroll::LINE_STEP,
                How::Keyboard,
                region.max,
                now,
            ),
        }
        self.dirty = true;
        self.request();
        true
    }

    /// A turn of the wheel or a touch of the pad over the point: the innermost region under it
    /// that can move that way scrolls, and one that cannot passes it to the one around it.
    fn wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        let Some(point) = self.pointer else { return };
        self.tip.wheel();
        self.sync_tip();
        let scale = self.scale();
        let (notches, pixels) = match delta {
            winit::event::MouseScrollDelta::LineDelta(_, y) => (y, None),
            winit::event::MouseScrollDelta::PixelDelta(p) => (0.0, Some(p.y as f32 / scale)),
        };
        if notches == 0.0 && pixels.is_none_or(|p| p == 0.0) {
            return;
        }
        // Positive means the content moves down, the offset up the way of the first line.
        let up = notches > 0.0 || pixels.is_some_and(|p| p > 0.0);
        let Some(tree) = &self.tree else { return };
        let region = tree.regions().into_iter().rev().find(|region| {
            within(region.rect, point)
                && region.max > 0.0
                && if up {
                    self.scrolls.target(region.key) > 0.0
                } else {
                    self.scrolls.target(region.key) < region.max
                }
        });
        let Some(region) = region else { return };
        let now = Instant::now();
        let (amount, how) = match pixels {
            Some(p) => (-p, How::Precise),
            None => {
                let lines = wheel_lines();
                let each =
                    scroll::notch(lines).unwrap_or_else(|| scroll::page_step(region.rect.height()));
                (-notches * each, How::Wheel)
            }
        };
        self.scrolls.by(region.key, amount, how, region.max, now);
        self.dirty = true;
        self.request();
    }

    /// Turns the window's text input on while a control that takes typing has the focus.
    fn follow_typing(&mut self) {
        let editing = self
            .focused
            .and_then(|f| self.tree.as_ref()?.controls().into_iter().find(|c| c.key == f))
            .is_some_and(|c| c.editable);
        if editing != self.typing {
            self.typing = editing;
            if let Some(open) = &self.open {
                open.window.set_ime_allowed(editing);
            }
        }
    }
}

/// The tree a screen reader is given: the window, and in it every control with its name.
fn access_tree(
    controls: &[Control],
    notes: &[Control],
    focus: Option<Key>,
    scale: f32,
) -> accesskit::TreeUpdate {
    use accesskit::{Node as AccessNode, NodeId, Rect, Role, TreeInfo, TreeUpdate};
    const ROOT: NodeId = NodeId(0);
    let mut root = AccessNode::new(Role::Window);
    root.set_label("Orca");
    let mut nodes = Vec::new();
    for (at, control) in controls.iter().chain(notes).enumerate() {
        // A note is told of and not reached: it takes no click and no focus.
        let reached = at < controls.len();
        let Some((role, label)) = &control.access else {
            // A live region may have no name of its own; it is spoken through its words.
            continue;
        };
        let mut node = AccessNode::new(*role);
        node.set_label(label.as_str());
        if reached {
            node.add_action(accesskit::Action::Click);
            node.add_action(accesskit::Action::Focus);
        }
        if control.busy {
            node.set_busy();
        }
        let speech = &control.speech;
        if control.disabled || speech.off {
            node.set_disabled();
        }
        if let Some(text) = &speech.description {
            node.set_description(text.as_str());
        }
        match speech.live {
            Some(crate::tree::Live::Polite) => node.set_live(accesskit::Live::Polite),
            Some(crate::tree::Live::Assertive) => node.set_live(accesskit::Live::Assertive),
            None => {}
        }
        if let Some(on) = speech.toggled {
            node.set_toggled(if on { accesskit::Toggled::True } else { accesskit::Toggled::False });
        }
        if let Some(text) = speech.value_text.as_ref().or(control.value.as_ref()) {
            node.set_value(text.as_str());
        }
        if let Some(open) = speech.expanded {
            node.set_expanded(open);
        }
        let r = control.rect;
        let s = f64::from(scale);
        node.set_bounds(Rect::new(
            f64::from(r.left) * s,
            f64::from(r.top) * s,
            f64::from(r.right) * s,
            f64::from(r.bottom) * s,
        ));
        root.push_child(NodeId(control.key));
        nodes.push((NodeId(control.key), node));
    }
    let focus = focus.filter(|key| nodes.iter().any(|(id, _)| id.0 == *key)).map_or(ROOT, NodeId);
    nodes.insert(0, (ROOT, root));
    TreeUpdate { nodes, tree: Some(TreeInfo::new(ROOT)), tree_id: accesskit::TreeId::ROOT, focus }
}

/// Brings a window up: shown, not minimized, in front and with the keyboard.
fn bring_forward(window: &Window) {
    window.set_visible(true);
    window.set_minimized(false);
    if let Some(handle) = hwnd(window) {
        crate::placement::recover(handle);
    }
    window.focus_window();
}

/// What is left to do when the window has glided to the other size.
#[derive(Clone, Copy, Debug)]
enum GlideEnd {
    /// The compact player: its exact size and place, and its level.
    Shrink { size: (f32, f32), at: PhysicalPosition<i32>, on_top: bool },
    /// The full window: its place and size, its least size and whether it was maximized.
    Grow { was: FullWindow, least: (f32, f32) },
}

/// Puts a window into the compact player or back. With `glide` the window goes from one size
/// to the other over a moment (compact.rs of 2.5.6, [`crate::glide`]): what is returned is the
/// glide, which the runner steps with each frame it draws, and what is left to do when it
/// ends. Without, the window changes at once and nothing is returned.
#[allow(clippy::too_many_arguments)]
fn compact_window(
    window: &Window,
    on: bool,
    on_top: bool,
    size: (f32, f32),
    least: (f32, f32),
    glide: bool,
    full: &mut Option<FullWindow>,
    last: &mut Option<PhysicalPosition<i32>>,
) -> Result<Option<(Glide, GlideEnd)>, String> {
    use winit::window::WindowLevel;
    let level = |top: bool| if top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
    match (on, *full) {
        (true, None) => {
            let maximized = window.is_maximized();
            if maximized {
                window.set_maximized(false);
            }
            let at = window
                .outer_position()
                .map_err(|error| format!("the window's place is not known: {error}"))?;
            let size_before = window.inner_size();
            let outer = window.outer_size();
            *full = Some(FullWindow { size: size_before, at, maximized });
            window.set_min_inner_size(None::<LogicalSize<f64>>);
            window.set_enabled_buttons(
                winit::window::WindowButtons::all() & !winit::window::WindowButtons::MAXIMIZE,
            );
            window.set_resizable(false);
            let scale = window.scale_factor();
            let small = (
                (f64::from(size.0) * scale).round() as i32,
                (f64::from(size.1) * scale).round() as i32,
            );
            // The first time, the small window stands in the full window's lower right corner.
            let to = last.unwrap_or(PhysicalPosition::new(
                at.x + outer.width as i32 - small.0,
                at.y + outer.height as i32 - small.1,
            ));
            let end = GlideEnd::Shrink { size, at: to, on_top };
            if glide {
                let from = Box4 { x: at.x, y: at.y, w: outer.width, h: outer.height };
                let there = Box4 { x: to.x, y: to.y, w: small.0 as u32, h: small.1 as u32 };
                return Ok(Some((Glide::new(from, there, Instant::now()), end)));
            }
            finish_glide(window, end);
            Ok(None)
        }
        (true, Some(_)) => {
            window.set_window_level(level(on_top));
            Ok(None)
        }
        (false, Some(was)) => {
            let stood = window
                .outer_position()
                .map_err(|error| format!("the window's place is not known: {error}"))?;
            *full = None;
            *last = Some(stood);
            let stood = Some(stood);
            window.set_window_level(WindowLevel::Normal);
            window.set_enabled_buttons(winit::window::WindowButtons::all());
            window.set_resizable(true);
            let end = GlideEnd::Grow { was, least };
            // A window on its way back to another display goes there at once: its pixels differ.
            let same_scale = window
                .available_monitors()
                .find(|monitor| {
                    let (at, size) = (monitor.position(), monitor.size());
                    was.at.x >= at.x
                        && was.at.y >= at.y
                        && was.at.x < at.x + size.width as i32
                        && was.at.y < at.y + size.height as i32
                })
                .is_some_and(|monitor| monitor.scale_factor() == window.scale_factor());
            if let (true, true, Some(stood)) = (glide, same_scale, stood) {
                let outer = window.outer_size();
                let from = Box4 { x: stood.x, y: stood.y, w: outer.width, h: outer.height };
                let there =
                    Box4 { x: was.at.x, y: was.at.y, w: was.size.width, h: was.size.height };
                return Ok(Some((Glide::new(from, there, Instant::now()), end)));
            }
            finish_glide(window, end);
            Ok(None)
        }
        (false, None) => Ok(None),
    }
}

/// What a change to the compact player or back ends with, once the window stands at the size
/// it is going to: the exact place and size, the layer and the least size.
fn finish_glide(window: &Window, end: GlideEnd) {
    use winit::window::WindowLevel;
    match end {
        GlideEnd::Shrink { size, at, on_top } => {
            let _ =
                window.request_inner_size(LogicalSize::new(f64::from(size.0), f64::from(size.1)));
            window.set_outer_position(at);
            window.set_window_level(if on_top {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            });
        }
        GlideEnd::Grow { was, least } => {
            window.set_outer_position(was.at);
            let _ = window.request_inner_size(was.size);
            window
                .set_min_inner_size(Some(LogicalSize::new(f64::from(least.0), f64::from(least.1))));
        }
    }
    if let Some(handle) = hwnd(window) {
        crate::placement::recover(handle);
    }
    if let GlideEnd::Grow { was, .. } = end
        && was.maximized
    {
        window.set_maximized(true);
    }
}

/// Gives the frameless window Windows' shadow: the frame is let one pixel into the bottom
/// of the client area, which the window's own pictures cover. The client area stays where it
/// is, so every pixel drawn is the pixel shown.
fn shadow(window: &Window) {
    use windows_gpu::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
    use windows_gpu::Win32::UI::Controls::MARGINS;
    let Some(hwnd) = hwnd(window) else { return };
    let margins = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 1 };
    // SAFETY: a plain call on the live window's own handle, with margins that live for it.
    let _ = unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) };
}

/// Puts the window's outer box at a place and size in one call, so that one step of the glide
/// is one resize and one frame.
fn place_box(window: &Window, to: Box4) {
    use windows_gpu::Win32::UI::WindowsAndMessaging::{
        SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos,
    };
    let Some(hwnd) = hwnd(window) else { return };
    // SAFETY: a plain call on the live window's own handle, with a box of plain numbers.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            to.x,
            to.y,
            i32::try_from(to.w).unwrap_or(i32::MAX),
            i32::try_from(to.h).unwrap_or(i32::MAX),
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
    };
}

/// The width of a slider's knob: the travel of its middle is the control's width less this.
const KNOB: f32 = 12.0;

/// How far along its travel a slider's knob would stand with the pointer at `point`: the
/// browser puts the middle of the knob under the pointer, so the ends are half a knob in.
fn travel(control: &Control, point: sk::Point) -> f32 {
    let run = (control.rect.width() - KNOB).max(1.0);
    ((point.x - control.rect.left - KNOB / 2.0) / run).clamp(0.0, 1.0)
}

/// Whether a point is in a rectangle.
fn within(rect: sk::Rect, point: sk::Point) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}

fn log_error(message: &str) {
    log::warn!(target: "orca::graphics", "{message}");
    eprintln!("orca-ui: {message}");
}

impl<A: App> ApplicationHandler<UserEvent> for Runner<A> {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        if let winit::event::StartCause::ResumeTimeReached { requested_resume, .. } = cause {
            if self.tip_at.is_some_and(|at| at <= requested_resume) {
                self.tip.tick(Instant::now());
                self.sync_tip();
            }
            if self.wake_at.is_some_and(|at| at <= requested_resume) {
                self.wake_at = None;
                if let Some(log) = &mut self.frame_log {
                    log.note("timer");
                }
                self.dirty = true;
                self.request();
            }
            if self.stats_due.is_some_and(|at| at <= requested_resume) {
                self.stats_due = None;
                if let (Some(log), Some(open)) = (&mut self.frame_log, &self.open) {
                    log.stats(frame_log::shown(&open.screen.swap_chain));
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // A submitted frame clears dirty even when the next beat is already due.
        // Leave that interval to live motion instead of queuing off-screen GPU work.
        if self.shown
            && !self.dirty
            && self.warm.is_some()
            && !self.beat_pending
            && !self.tweens.moving()
            && !self.scrolls.moving()
            && self.glide.is_none()
        {
            self.warm_step();
            if self.warm.is_some() {
                event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now()));
                return;
            }
        }
        let at = [self.wake_at, self.stats_due, self.tip_at].into_iter().flatten().min();
        event_loop.set_control_flow(match at {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        if let Err(error) = self.open(event_loop) {
            self.failed = Some(error);
            event_loop.exit();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        if let Some(log) = &mut self.frame_log {
            log.note(match &event {
                UserEvent::Wake => "user-wake",
                UserEvent::Show => "user-show",
                UserEvent::Exit => "user-exit",
                UserEvent::Access(_) => "user-access",
                UserEvent::Beat => "beat",
            });
        }
        match event {
            UserEvent::Beat => {
                if self.beat_pending
                    || self.tweens.moving()
                    || self.scrolls.moving()
                    || self.glide.is_some()
                {
                    self.beat_pending = false;
                    self.beat_at = Some(Instant::now());
                    if let Some(open) = &self.open {
                        open.window.request_redraw();
                    }
                } else if let Some(vsync) = &self.vsync {
                    vsync.stop();
                }
            }
            UserEvent::Wake => {
                self.with_frame(|app, frame| app.event(Event::Woken, frame));
                self.run_commands();
                if self.app.changed() {
                    self.dirty = true;
                    self.request();
                }
            }
            UserEvent::Show => {
                if let Some(open) = &self.open {
                    bring_forward(&open.window);
                }
                self.minimized = false;
                self.send(Event::Seen(true));
            }
            UserEvent::Exit => event_loop.exit(),
            UserEvent::Access(event) => match event.window_event {
                accesskit_winit::WindowEvent::InitialTreeRequested => {
                    self.dirty = true;
                    self.request();
                }
                accesskit_winit::WindowEvent::ActionRequested(request) => match request.action {
                    accesskit::Action::Click => self.send(Event::Activate(request.target_node.0)),
                    accesskit::Action::Focus => {
                        self.focused = Some(request.target_node.0);
                        self.focus_visible = true;
                        self.dirty = true;
                        self.request();
                    }
                    _ => {}
                },
                accesskit_winit::WindowEvent::AccessibilityDeactivated => {}
            },
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some(log) = &mut self.frame_log
            && !matches!(event, WindowEvent::RedrawRequested | WindowEvent::CursorMoved { .. })
        {
            log.note(&format!("{event:?}"));
        }
        if let Some(open) = &mut self.open {
            open.access.process_event(&open.window, &event);
            if matches!(
                event,
                WindowEvent::Moved(_)
                    | WindowEvent::Resized(_)
                    | WindowEvent::ScaleFactorChanged { .. }
            ) {
                open.follow_monitor();
            }
        }
        match event {
            WindowEvent::CloseRequested => self.send(Event::CloseRequested),
            WindowEvent::Resized(size) => {
                let gone = size.width == 0
                    || size.height == 0
                    || self
                        .open
                        .as_ref()
                        .is_some_and(|open| open.window.is_minimized() == Some(true));
                if gone != self.minimized {
                    self.minimized = gone;
                    if gone {
                        self.beat_pending = false;
                        self.beat_at = None;
                        if let Some(vsync) = &self.vsync {
                            vsync.stop();
                        }
                    } else if let Some(handle) =
                        self.open.as_ref().and_then(|open| hwnd(&open.window))
                    {
                        crate::placement::recover(handle);
                    }
                    self.send(Event::Seen(!gone));
                }
                if gone {
                    return;
                }
                if let Some(open) = &mut self.open
                    && let Err(error) = open.screen.resize(
                        &mut open.card,
                        size.width,
                        size.height,
                        self.frame_log.as_mut(),
                    )
                {
                    log_error(&error.to_string());
                }
                self.dirty = true;
                // Drawn at once, so the window never shows stretched buffers while it is sized.
                self.redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.dirty = true;
                self.request();
            }
            WindowEvent::Focused(focused) => {
                if focused {
                    self.text_percent = windows_text_percent();
                }
                self.active = focused;
                self.dirty = true;
                self.request();
            }
            WindowEvent::CursorMoved { position, .. } => self.pointer_moved(position),
            WindowEvent::CursorLeft { .. } => {
                self.pointer = None;
                self.tip.left();
                self.sync_tip();
                if self.hovered.take().is_some() {
                    self.dirty = true;
                    self.request();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => self.mouse(state, button),
            WindowEvent::MouseWheel { delta, .. } => self.wheel(delta),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let text = event.text.as_ref().map(ToString::to_string);
                self.keyboard(event.logical_key, text);
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.mods = Mods {
                    shift: state.shift_key(),
                    ctrl: state.control_key(),
                    alt: state.alt_key(),
                };
            }
            WindowEvent::Ime(ime) => match ime {
                winit::event::Ime::Preedit(text, cursor) => {
                    self.send(Event::Compose(Compose::Preedit(text, cursor)))
                }
                winit::event::Ime::Commit(text) => self.send(Event::Compose(Compose::Commit(text))),
                winit::event::Ime::Enabled | winit::event::Ime::Disabled => {}
            },
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
        if self.closing {
            event_loop.exit();
        }
    }
}

#[cfg(test)]
mod sample_tests {
    use super::*;

    #[test]
    fn larger_text_preserves_the_layout_on_scaled_and_small_displays() {
        let least = (880.0, 600.0);
        assert_eq!(content_scale(1.0, (1100, 740), least, 120), 1.2);
        assert_eq!(content_scale(1.5, (1650, 1200), least, 150), 1.875);
        assert_eq!(content_scale(1.0, (1100, 660), least, 225), 1.1);
        assert_eq!(content_scale(1.5, (880, 600), least, 225), 1.5);
        assert_eq!(content_scale(1.5, (1650, 1200), least, 0), 1.5);
    }

    #[test]
    fn a_working_target_retains_multisampling() {
        let mut samples = 4;
        let mut surface =
            drawing_surface(&mut samples, true, |_| sk::surfaces::raster_n32_premul((32, 32)))
                .expect("drawing surface");
        assert_eq!(samples, 4);
        assert!(resolves_colour(&mut surface));
    }

    #[test]
    fn black_pixels_fall_back_once_and_stay_at_one_after_resize() {
        let mut samples = 4;
        let mut calls = Vec::new();
        let mut allocate = |count| {
            calls.push(count);
            let mut surface = sk::surfaces::raster_n32_premul((32, 32))?;
            if count == 4 {
                // Simulate a successful readback of black pixels despite drawing.
                surface.canvas().clear(sk::Color::BLACK);
                surface.canvas().clip_rect(sk::Rect::default(), sk::ClipOp::Intersect, false);
            }
            Some(surface)
        };
        assert!(drawing_surface(&mut samples, true, &mut allocate).is_some());
        assert!(drawing_surface(&mut samples, false, &mut allocate).is_some());
        assert_eq!(calls, [4, 1, 1]);
    }

    #[test]
    fn a_uniform_resolve_and_an_unreadable_target_both_fall_back() {
        for size in [(32, 32), (1, 1)] {
            let mut samples = 4;
            let surface = drawing_surface(&mut samples, true, |count| {
                if count == 1 {
                    return sk::surfaces::raster_n32_premul((32, 32));
                }
                let mut surface = sk::surfaces::raster_n32_premul(size)?;
                // A green centre by itself would miss a broken resolve outside the circle.
                surface.canvas().clear(sk::Color::GREEN);
                surface.canvas().clip_rect(sk::Rect::default(), sk::ClipOp::Intersect, false);
                Some(surface)
            });
            assert!(surface.is_some());
            assert_eq!(samples, 1);
        }
    }

    #[test]
    fn allocation_failure_retries_only_the_multisample_target() {
        let mut samples = 4;
        let mut calls = Vec::new();
        assert!(
            drawing_surface(&mut samples, false, |count| {
                calls.push(count);
                None
            })
            .is_none()
        );
        assert_eq!(calls, [4, 1]);
    }
}
