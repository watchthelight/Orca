// <wtl> project: orca | file: apps/native/src/host.rs | author: watchthelight </wtl>
//! What the shell library asks of the program around it: the two folders and a way out.
//!
//! The data folder is the one the Tauri program uses (`app_local_data_dir` of the identifier
//! `org.watchthelight.orca`), so a copy that was installed for the WebView program finds its
//! friends, its sign-ins and its crash notes. The resource folder is the one the program file
//! stands in, which is where the installer puts the license notices.

use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, PoisonError};

use orca_ui::window::Waker;

/// The folder name Tauri gives this program under the local application data folder.
pub const IDENTIFIER: &str = "org.watchthelight.orca";

/// The folder for what Orca keeps on this computer.
pub fn data_folder() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("ORCA_DEV_DATA_DIR") {
        return Some(PathBuf::from(dir));
    }
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(IDENTIFIER))
}

/// The `Host` of the shell library over this program's window.
#[derive(Debug, Default)]
pub struct NativeHost {
    waker: Mutex<Option<Waker>>,
    code: AtomicI32,
}

impl NativeHost {
    /// The window's waker, once the loop runs: from then on an exit ends the loop.
    pub fn attach(&self, waker: Waker) {
        *self.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
    }

    /// The code the program ends with.
    pub fn code(&self) -> i32 {
        self.code.load(Ordering::SeqCst)
    }
}

impl orca_app::Host for NativeHost {
    fn data_dir(&self) -> Option<PathBuf> {
        data_folder()
    }

    fn resource_dir(&self) -> Option<PathBuf> {
        std::env::current_exe().ok()?.parent().map(PathBuf::from)
    }

    fn exit(&self, code: i32) {
        self.code.store(code, Ordering::SeqCst);
        let waker = self.waker.lock().unwrap_or_else(PoisonError::into_inner).clone();
        match waker {
            Some(waker) => waker.exit(),
            None => std::process::exit(code),
        }
    }
}
