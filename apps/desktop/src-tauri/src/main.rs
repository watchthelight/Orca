// <wtl> project: orca | file: apps/desktop/src-tauri/src/main.rs | author: watchthelight </wtl>
//! Entry point of the Orca desktop app. Release builds have no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    // Read the clock before anything else: every startup time Orca reports counts from here.
    let launched = Instant::now();
    #[cfg(all(windows, not(debug_assertions)))]
    if let Some(code) = orca_install::run() {
        return code;
    }
    orca_desktop::run(launched)
}
