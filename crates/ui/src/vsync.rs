// <wtl> project: orca | file: crates/ui/src/vsync.rs | author: watchthelight </wtl>
//! The beat a moving frame is drawn on: the display's own refresh, read on a thread of its own,
//! as Chromium paces the frames of WebView2 (its GPU vsync thread). The window presents without
//! waiting (sync interval 0) and draws its next moving frame on the next beat, so a frame is
//! never held back behind the compositor. Presenting with sync interval 1 instead made Present
//! block for two refreshes whenever the display's refresh and the compositor's drifted apart,
//! which in the test machine dropped a frame every few (2026-12-17, PresentMon records of 2.5.6
//! and 2.6 in report pm-256 and pace-260-fix1). The thread sleeps while nothing moves.
#![allow(unsafe_code)]

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows_gpu::Win32::Graphics::Dxgi::IDXGIOutput;

/// The display a beat is read from. DXGI's objects may be used from any thread.
struct Output(IDXGIOutput);

// SAFETY: DXGI objects are free-threaded; the output is only asked to wait for its refresh.
unsafe impl Send for Output {}

#[derive(Default)]
struct State {
    /// Identity only. The window thread owns the monitor handle.
    monitor: Option<isize>,
    output: Option<Output>,
    quit: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

/// The beat thread. Dropping it ends the thread.
pub struct Vsync {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

/// A beat when the display cannot be asked: sixty a second.
const FALLBACK: Duration = Duration::from_micros(16_667);

impl Vsync {
    /// Starts the thread; `beat` is called once a refresh while beats are wanted. `None` when
    /// no thread could be started: the window then draws its moving frames back to back.
    pub fn start(beat: impl Fn() + Send + 'static) -> Option<Self> {
        let shared = Arc::new(Shared::default());
        let inner = Arc::clone(&shared);
        let thread = thread::Builder::new().name("orca-vsync".into());
        let thread = thread.spawn(move || run(&inner, &beat)).ok()?;
        Some(Self { shared, thread: Some(thread) })
    }

    /// Resolve the output once when motion begins and again if the window crosses displays.
    pub fn want(&self, monitor: isize, output: impl FnOnce() -> Option<IDXGIOutput>) {
        let mut state = self.shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.monitor != Some(monitor) {
            state.output = output().map(Output);
            state.monitor = Some(monitor);
            self.shared.wake.notify_one();
        }
    }

    pub fn stop(&self) {
        let mut state = self.shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.monitor = None;
    }
}

impl Drop for Vsync {
    fn drop(&mut self) {
        {
            let mut state = self.shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.quit = true;
        }
        self.shared.wake.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(shared: &Shared, beat: &dyn Fn()) {
    let mut immediate = false;
    loop {
        let output = {
            let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            while state.monitor.is_none() && !state.quit {
                immediate = false;
                state = shared.wake.wait(state).unwrap_or_else(PoisonError::into_inner);
            }
            if state.quit {
                return;
            }
            state.output.as_ref().map(|o| o.0.clone())
        };
        let start = Instant::now();
        // SAFETY: a plain COM call on a live output; it returns at the display's next refresh.
        let waited = output.is_some_and(|o| unsafe { o.WaitForVBlank() }.is_ok());
        // One call can land just before a refresh. Consecutive returns
        // this fast would spin a core and flood the window with beats.
        let quick = start.elapsed() < Duration::from_millis(1);
        if !waited || (immediate && quick) {
            thread::sleep(FALLBACK);
        }
        immediate = quick;
        beat();
    }
}

#[cfg(test)]
mod tests {
    use super::{Arc, Shared, Vsync};

    #[test]
    fn active_motion_follows_the_display_without_querying_every_frame() {
        let vsync = Vsync { shared: Arc::new(Shared::default()), thread: None };
        let mut queries = Vec::new();
        for monitor in [2, 2, 1, 1, 5, 2] {
            vsync.want(monitor, || {
                queries.push(monitor);
                None
            });
        }
        vsync.stop();
        vsync.want(2, || {
            queries.push(2);
            None
        });
        assert_eq!(queries, [2, 1, 5, 2, 2]);
    }
}
