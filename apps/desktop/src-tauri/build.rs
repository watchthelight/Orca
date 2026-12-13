// <wtl> project: orca | file: apps/desktop/src-tauri/build.rs | author: watchthelight </wtl>
//! Build script of the desktop shell.
//!
//! Naming the commands here turns each of them into a permission. Without this list every window
//! could call every command. With it a window can call only what its file in `capabilities/`
//! grants, and `tests/shell_config.rs` pins those grants.

/// Every command in `src/lib.rs`. A command missing here cannot be called by any window.
const COMMANDS: &[&str] = &[
    "startup_state",
    "splash_painted",
    "interface_ready",
    "quit_app",
    "app_info",
    "player_status",
    "open_player",
    "restart_player",
    "update_check",
    "update_install",
    "pod_create",
    "pod_join",
    "pod_command",
    "pod_view",
    "pod_telemetry",
    "pod_reach",
    "pod_close",
    "track_search",
    "track_link",
    "cover",
    "player_cover",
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
    "log_page",
    "logs_preview",
    "logs_send",
    "crash_pending",
    "crash_send",
    "crash_forget",
    "usage_state",
    "usage_set",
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
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    let attributes = tauri_build::Attributes::new().app_manifest(manifest);
    tauri_build::try_build(attributes).expect("the Tauri build step failed");
}
