// <wtl> project: orca | file: crates/app/build.rs | author: watchthelight </wtl>
//! Build script of the shell's library.
//!
//! The client ids of Orca's apps at the services are built in when the build has them
//! (src/accounts.rs, src/discord.rs). They are not secrets. The license notices are built into
//! the program when `scripts/notices/build.mjs` has written them.

fn main() {
    println!("cargo:rerun-if-env-changed=ORCA_SPOTIFY_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=ORCA_TIDAL_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=ORCA_DISCORD_CLIENT_ID");
    embed_notices();
}

/// Builds the license notices into the program when `scripts/notices/build.mjs` has written
/// them, so that a program run without its installer, as the release's `Orca.exe` is, still
/// shows them under "Show licenses". A release build sets `ORCA_REQUIRE_NOTICES`, and then a
/// missing file stops the build.
fn embed_notices() {
    println!("cargo:rustc-check-cfg=cfg(orca_notices)");
    println!("cargo:rerun-if-env-changed=ORCA_REQUIRE_NOTICES");
    let manifest =
        std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let file = manifest.join("../../target/notices/THIRD-PARTY-NOTICES.txt");
    println!("cargo:rerun-if-changed={}", file.display());
    if file.is_file() {
        println!("cargo:rustc-cfg=orca_notices");
        println!("cargo:rustc-env=ORCA_NOTICES_FILE={}", file.display());
    } else if std::env::var_os("ORCA_REQUIRE_NOTICES").is_some() {
        panic!("{} is missing: run scripts/notices/build.mjs first", file.display());
    }
}
