// <wtl> project: orca | file: apps/desktop/src-tauri/build.rs | author: watchthelight </wtl>
//! Build script of the desktop shell.
//!
//! Naming the commands here turns each of them into a permission. Without this list every window
//! could call every command. With it a window can call only what its file in `capabilities/`
//! grants, and `tests/shell_config.rs` pins those grants.

/// Every command in `src/lib.rs`. A command missing here cannot be called by any window.
const COMMANDS: &[&str] = &[
    "startup_state",
    "splash_ready",
    "splash_painted",
    "interface_ready",
    "quit_app",
    "app_info",
    "player_status",
    "open_player",
    "restart_player",
    "desktop_shortcut",
    "update_check",
    "update_install",
    "pod_create",
    "pod_join",
    "pod_command",
    "pod_view",
    "pod_telemetry",
    "pod_reach",
    "pod_close",
    "webcontrol_start",
    "webcontrol_stop",
    "webcontrol_opened",
    "sky_locate",
    "track_search",
    "track_link",
    "cover",
    "player_cover",
    "sky_map",
    "quit_orca",
    "sync_presets",
    "take_invitation",
    "compact_player",
    "clear_matches",
    "license_notices",
    "accounts",
    "account_sign_in",
    "account_cancel",
    "account_sign_out",
    "library_state",
    "library_playlists",
    "library_albums",
    "library_tracks",
    "library_find",
    "library_artist",
    "library_liked",
    "library_like",
    "library_add",
    "friends_state",
    "friends_set",
    "friends_forget",
    "friends_stats",
    "friends_summary",
    "friends_list",
    "friends_code",
    "friends_ask",
    "friends_answer",
    "friends_remove",
    "friends_picture",
    "listed_pods",
    "listed_ask",
    "log_page",
    "logs_preview",
    "logs_send",
    "crash_pending",
    "crash_send",
    "crash_forget",
    "usage_state",
    "usage_set",
    "web_control_theme",
    "discord_set",
    "discord_state",
    "discord_account",
    "discord_sign_in",
    "discord_sign_out",
    "discord_picture",
    "open_page",
    "link_shorten",
    "account_picture",
    "avatar_save",
    "avatar_get",
    "avatar_clear",
];

fn main() {
    // The client ids of Orca's apps at the two services are built in when the build has them
    // (src/accounts.rs). They are not secrets.
    println!("cargo:rerun-if-env-changed=ORCA_SPOTIFY_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=ORCA_TIDAL_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=ORCA_DISCORD_CLIENT_ID");
    embed_notices();
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    let attributes = tauri_build::Attributes::new().app_manifest(manifest);
    tauri_build::try_build(attributes).expect("the Tauri build step failed");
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
    let file = manifest.join("../../../target/notices/THIRD-PARTY-NOTICES.txt");
    println!("cargo:rerun-if-changed={}", file.display());
    if file.is_file() {
        println!("cargo:rustc-cfg=orca_notices");
        println!("cargo:rustc-env=ORCA_NOTICES_FILE={}", file.display());
    } else if std::env::var_os("ORCA_REQUIRE_NOTICES").is_some() {
        panic!("{} is missing: run scripts/notices/build.mjs first", file.display());
    }
}
