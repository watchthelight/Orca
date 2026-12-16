// <wtl> project: orca | file: apps/native/build.rs | author: watchthelight </wtl>
//! Asks the linker to embed a manifest that depends on version 6 of the common controls.
//!
//! The tray menu's crate (muda, under tray-icon) imports from comctl32 what only version 6 has,
//! and a program without that dependency in its manifest loads version 5 and does not start
//! (`STATUS_ENTRYPOINT_NOT_FOUND`). The Tauri program gets the manifest from its own build step;
//! this program has none, so the linker writes it. It applies to the tests too, which link the
//! same code.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
}
