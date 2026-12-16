// <wtl> project: orca | file: crates/ui/src/frame_log.rs | author: watchthelight </wtl>
//! The frame record: with `ORCA_DEV_FRAME_LOG=<path>` set, one line for every frame the window
//! presents, for `scripts/motion/pace-native.py`. Without it nothing is read, kept or written.
//!
//! Every time is a reading of the performance counter (`QueryPerformanceCounter`), the clock
//! DXGI stamps a frame's display with, and the file's first line says its frequency. A frame's
//! line holds:
//!
//! - `id`: the swap chain's count of presents when this frame was handed over;
//! - `start`, `end`: the processor's time when the frame's work began (the top of the draw) and
//!   ended (the picture is submitted, just before `Present`);
//! - `view`, `laid`, `paint`: when the screen's view was built, laid out and painted, to show
//!   which part of the work a long frame spent its time in;
//! - `ret`: when `Present(1)` returned;
//! - `more`: 1 when the frame asked for another one at once (a transition or a scroll is on its
//!   way), 0 when the window then waits for something to change;
//! - `shown`, `sync`, `refresh`: what `IDXGISwapChain::GetFrameStatistics` said at that moment.
//!   It describes the frame that went to the screen last, which is an earlier one than this:
//!   `shown` is its present count, `sync` the counter's reading at the vertical blank it was
//!   shown at, `refresh` the count of refreshes then.
//!
//! A line `stats` carries the same three after a pause, so the last frames of a run are
//! confirmed too.
#![allow(unsafe_code)]

use std::fs::File;
use std::io::Write;

use windows_gpu::Win32::Graphics::Dxgi::{DXGI_FRAME_STATISTICS, IDXGISwapChain3};
use windows_gpu::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

/// What the swap chain said about the frame shown last.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub count: u32,
    pub sync: i64,
    pub refresh: u32,
}

/// The reading of the performance counter now.
pub fn now() -> i64 {
    let mut ticks = 0_i64;
    // SAFETY: a plain call that writes one integer.
    let _ = unsafe { QueryPerformanceCounter(&mut ticks) };
    ticks
}

/// What `GetFrameStatistics` has, if it has anything yet.
pub fn shown(swap_chain: &IDXGISwapChain3) -> Option<Shown> {
    let mut stats = DXGI_FRAME_STATISTICS::default();
    // SAFETY: a plain COM call that fills the structure.
    unsafe { swap_chain.GetFrameStatistics(&mut stats) }.ok()?;
    Some(Shown {
        count: stats.PresentCount,
        sync: stats.SyncQPCTime,
        refresh: stats.PresentRefreshCount,
    })
}

/// What one frame took, from the window's draw.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub id: u32,
    pub start: i64,
    pub end: i64,
    pub ret: i64,
    /// When the view was built, laid out and painted, in that order.
    pub parts: [i64; 3],
    pub more: bool,
    pub shown: Option<Shown>,
}

/// The open record.
#[derive(Debug)]
pub struct FrameLog {
    file: File,
}

impl FrameLog {
    /// Opens the file `ORCA_DEV_FRAME_LOG` names, or `None` when it is not set or cannot be
    /// made.
    pub fn from_env() -> Option<Self> {
        let path = std::env::var_os("ORCA_DEV_FRAME_LOG")?;
        let mut file = File::create(path).ok()?;
        let mut hz = 0_i64;
        // SAFETY: a plain call that writes one integer.
        let _ = unsafe { QueryPerformanceFrequency(&mut hz) };
        writeln!(file, "# orca frame log 1 qpc_hz={hz}").ok()?;
        Some(Self { file })
    }

    /// One frame.
    pub fn frame(&mut self, t: &Timing) {
        let (shown, sync, refresh) = t.shown.map_or((0, 0, 0), |s| (s.count, s.sync, s.refresh));
        let _ = writeln!(
            self.file,
            "frame id={} start={} end={} ret={} view={} laid={} paint={} more={} shown={shown} sync={sync} refresh={refresh}",
            t.id,
            t.start,
            t.end,
            t.ret,
            t.parts[0],
            t.parts[1],
            t.parts[2],
            u8::from(t.more),
        );
    }

    /// What woke the window, in a few words, at this time.
    pub fn note(&mut self, what: &str) {
        let what: String = what.chars().take(48).filter(|c| !c.is_whitespace()).collect();
        let _ = writeln!(self.file, "wake at={} what={what}", now());
    }

    /// One step of the card's warming: when it began and ended.
    pub fn warm(&mut self, step: usize, start: i64, end: i64) {
        let _ = writeln!(self.file, "warm step={step} start={start} end={end}");
    }

    /// The statistics alone, a little after the last frame.
    pub fn stats(&mut self, s: Option<Shown>) {
        if let Some(s) = s {
            let _ = writeln!(
                self.file,
                "stats shown={} sync={} refresh={}",
                s.count, s.sync, s.refresh
            );
        }
    }
}
