// <wtl> project: orca | file: crates/players/build.rs | author: watchthelight </wtl>
//! The attach scripts are embedded into the binary with `include_str!` from OUT_DIR. This build
//! step puts them there. By default it copies them through unchanged, so a plain `cargo build`
//! needs nothing but Rust and the scripts stay readable while you work on them. When
//! `ORCA_OBFUSCATE=1` is set (the release build sets it), it runs `scripts/obfuscate.mjs` over
//! each one with Node, which tangles the shipped copy. That script checks its result before it
//! writes it: the external names are all still there, the result is one expression that parses
//! inside the call `src/attach/mod.rs` builds, and it evaluates to an async function of the same
//! arity. It exits non-zero otherwise, so a bad obfuscation fails the build instead of shipping.
//! It does not prove the two behave alike in a player: only a run against the player does.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The scripts, by file name, that are embedded and so must be placed in OUT_DIR. Keep this in
/// step with the `include_str!` calls in src/attach/mod.rs.
const SCRIPTS: [&str; 20] = [
    "spotify.js",
    "spotify-catalog.js",
    "spotify-control.js",
    "spotify-library.js",
    "tidal.js",
    "tidal-catalog.js",
    "tidal-control.js",
    "youtube-music.js",
    "youtube-music-catalog.js",
    "youtube-music-control.js",
    "qobuz.js",
    "qobuz-catalog.js",
    "qobuz-control.js",
    "qobuz-modules.js",
    "apple-music.js",
    "apple-music-catalog.js",
    "apple-music-control.js",
    "soundcloud.js",
    "soundcloud-catalog.js",
    "soundcloud-control.js",
];

fn main() {
    let manifest =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let src_dir = manifest.join("src").join("attach");
    let repo_root = manifest
        .parent()
        .and_then(Path::parent)
        .expect("the crate sits two directories below the repository root")
        .to_path_buf();

    let obfuscate = env::var("ORCA_OBFUSCATE").ok().as_deref() == Some("1");
    println!("cargo:rerun-if-env-changed=ORCA_OBFUSCATE");
    println!("cargo:rerun-if-changed=build.rs");

    for name in SCRIPTS {
        let src = src_dir.join(name);
        let dst = out.join(name);
        println!("cargo:rerun-if-changed={}", src.display());

        if obfuscate {
            let script = repo_root.join("scripts").join("obfuscate.mjs");
            println!("cargo:rerun-if-changed={}", script.display());
            let status = Command::new("node")
                .arg(&script)
                .arg(&src)
                .arg(&dst)
                .current_dir(&repo_root)
                .status()
                .unwrap_or_else(|e| {
                    panic!("ORCA_OBFUSCATE=1 but Node could not be run for {name}: {e}")
                });
            if !status.success() {
                panic!("obfuscation of {name} failed; see scripts/obfuscate.mjs output above");
            }
        } else {
            fs::copy(&src, &dst)
                .unwrap_or_else(|e| panic!("could not place {name} in OUT_DIR: {e}"));
        }
    }
}
