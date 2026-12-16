// <wtl> project: orca | file: apps/desktop/src-tauri/tests/shell_config.rs | author: watchthelight </wtl>
//! Pins what the two windows are and what each of them may ask of the shell.
//!
//! These are settings, so nothing else fails when one of them drifts. A command left out of
//! `build.rs` cannot be called by any window. A grant in the wrong file hands a window a command
//! it has no use for. A looser content policy ships without a compile error. Each table below is
//! the intended state, and a change to it has to be made here as well.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};

const CONFIG: &str = include_str!("../tauri.conf.json");
const SPLASH_GRANTS: &str = include_str!("../capabilities/splash.json");
const MAIN_GRANTS: &str = include_str!("../capabilities/main.json");
const BUILD_SCRIPT: &str = include_str!("../build.rs");
const SHELL: &str = include_str!("../src/lib.rs");
const SPLASH_HTML: &str = include_str!("../../splash.html");
const TITLE_BAR: &str = include_str!("../../src/chrome/TitleBar.svelte");

/// The one file of each page that asks the shell for anything.
const SPLASH_PAGE: &str = "splash/splash.ts";
const MAIN_PAGE: &str = "lib/shell.ts";

/// The commands each window may call. No command is granted to both.
const SPLASH_COMMANDS: &[&str] = &["startup_state", "splash_ready", "splash_painted", "quit_app"];
const MAIN_COMMANDS: &[&str] = &[
    "interface_ready",
    "app_info",
    "player_status",
    "open_player",
    "restart_player",
    "installation_state",
    "install_orca",
    "uninstall_orca",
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

/// What each window may ask of Tauri itself. Neither window has a title bar from Windows, so
/// each is moved by its own page. The main window also draws the three window controls, and it
/// listens for its own changes of size to know which of maximize and restore to show.
const SPLASH_CORE: &[&str] = &["core:event:allow-listen", "core:window:allow-start-dragging"];
const MAIN_CORE: &[&str] = &[
    "core:event:allow-listen",
    "core:event:allow-unlisten",
    "core:window:allow-start-dragging",
    "core:window:allow-internal-toggle-maximize",
    "core:window:allow-toggle-maximize",
    "core:window:allow-is-maximized",
    "core:window:allow-minimize",
    "core:window:allow-close",
];

fn parse(text: &str) -> Value {
    serde_json::from_str(text).expect("the file is JSON")
}

fn set<'a>(names: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    names.into_iter().map(str::to_owned).collect()
}

fn strings(list: &Value) -> BTreeSet<String> {
    set(list.as_array().expect("a list").iter().map(|item| item.as_str().expect("a string")))
}

/// The permission Tauri derives from a command name.
fn permission(command: &str) -> String {
    format!("allow-{}", command.replace('_', "-"))
}

fn grants(commands: &[&str], core: &[&str]) -> BTreeSet<String> {
    commands.iter().map(|command| permission(command)).chain(set(core.iter().copied())).collect()
}

/// The text of the first bracketed list that follows `marker`.
fn list_after<'a>(source: &'a str, marker: &str) -> &'a str {
    let (_, rest) = source.split_once(marker).expect("the marker is in the file");
    let (_, rest) = rest.split_once('[').expect("a list follows the marker");
    let (list, _) = rest.split_once(']').expect("the list is closed");
    list
}

/// Every command name a file passes to `invoke`.
fn invoked(source: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (at, word) in source.match_indices("invoke") {
        // `invoke("name")` or `invoke<Type>("name")`. Anything else is the import line.
        let rest = &source[at + word.len()..];
        let rest = match rest.strip_prefix('<') {
            Some(typed) => typed.split_once('>').map_or("", |(_, after)| after),
            None => rest,
        };
        if let Some(call) = rest.strip_prefix("(\"") {
            let (name, _) = call.split_once('"').expect("the name is closed");
            names.insert(name.to_owned());
        }
    }
    names
}

/// Every script and component of the interface, by its path under `src/`.
fn interface_sources() -> Vec<(String, String)> {
    fn walk(folder: &Path, root: &Path, found: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(folder).expect("the folder can be listed") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk(&path, root, found);
                continue;
            }
            let name = path.strip_prefix(root).expect("under src").to_string_lossy();
            let name = name.replace('\\', "/");
            if name.ends_with(".ts") || name.ends_with(".svelte") {
                found.push((name, std::fs::read_to_string(&path).expect("the file is text")));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src");
    let mut found = Vec::new();
    walk(&root, &root, &mut found);
    found
}

#[test]
fn the_loading_window_comes_first_and_the_main_window_waits() {
    let config = parse(CONFIG);
    let windows = config["app"]["windows"].as_array().expect("a list of windows");
    let labels: Vec<&str> =
        windows.iter().map(|window| window["label"].as_str().expect("a label")).collect();
    assert_eq!(labels, ["splash", "main"]);

    // Create the loading window immediately, but keep it hidden until the page is ready.
    let splash = &windows[0];
    assert_ne!(splash["create"], json!(false));
    assert_eq!(splash["visible"], json!(false));
    assert_eq!(splash["url"], json!("splash.html"));

    let main = &windows[1];
    assert_eq!(main["create"], json!(false), "the shell creates it once the loading window drew");
    assert_eq!(main["visible"], json!(false), "it is shown when the interface is ready");
    assert_eq!(main["url"], json!("index.html"));
}

#[test]
fn the_shipped_content_policy_is_the_strict_one() {
    let config = parse(CONFIG);
    let security = &config["app"]["security"];
    let shipped = json!({
        "default-src": "'self'",
        "script-src": "'self'",
        "style-src": "'self'",
        "img-src": "'self' data: blob:",
        "font-src": "'self'",
        // 'self' lets a page read the files that ship with it: the night sky's maps
        // (docs/design/milky-way.md). Nothing from elsewhere: the finer maps come from the shell.
        "connect-src": "'self' ipc: https://ipc.localhost",
        "object-src": "'none'",
        "base-uri": "'none'",
        "form-action": "'none'"
    });
    assert_eq!(security["csp"], shipped);

    // The development policy may differ only where the development server needs it: styles it
    // injects, and its own address for reloads.
    let development = security["devCsp"].as_object().expect("a development policy");
    let shipped = shipped.as_object().expect("an object");
    assert_eq!(
        development.keys().collect::<Vec<_>>(),
        shipped.keys().collect::<Vec<_>>(),
        "both policies set the same directives"
    );
    for (directive, value) in development {
        if directive != "style-src" && directive != "connect-src" {
            assert_eq!(value, &shipped[directive], "{directive} differs in development");
        }
    }
    assert_eq!(config["app"]["withGlobalTauri"], json!(false));
}

#[test]
fn each_window_is_granted_exactly_its_own_commands() {
    for (file, window, commands, core) in [
        (SPLASH_GRANTS, "splash", SPLASH_COMMANDS, SPLASH_CORE),
        (MAIN_GRANTS, "main", MAIN_COMMANDS, MAIN_CORE),
    ] {
        let capability = parse(file);
        assert_eq!(capability["identifier"], json!(window));
        assert_eq!(capability["windows"], json!([window]), "{window}: one file, one window");
        assert_eq!(capability.get("webviews"), None, "{window}: no grant by webview label");
        assert_eq!(capability.get("remote"), None, "{window}: no grant to remote pages");
        assert_eq!(strings(&capability["permissions"]), grants(commands, core), "{window}");
    }
}

/// Neither window has a title bar from Windows. Each page offers a part of itself as the handle,
/// and that only works with the grant.
#[test]
fn both_windows_can_be_moved() {
    let config = parse(CONFIG);
    for (index, page, file) in [(0, SPLASH_HTML, SPLASH_GRANTS), (1, TITLE_BAR, MAIN_GRANTS)] {
        assert_eq!(config["app"]["windows"][index]["decorations"], json!(false));
        assert!(page.contains("data-tauri-drag-region=\"deep\""));
        let granted = strings(&parse(file)["permissions"]);
        assert!(granted.contains("core:window:allow-start-dragging"));
    }
}

/// The pages, and the page's questions to the shell, have addresses under loopback names. With
/// the http scheme a question that is under way while the window closes is sent as it is to
/// whatever listens on port 80 of this computer (docs/evidence/network). With https the
/// listener would need a certificate that Windows trusts to be sent anything.
#[test]
fn every_window_uses_the_https_addresses() {
    let config = parse(CONFIG);
    for window in config["app"]["windows"].as_array().expect("a list of windows") {
        assert_eq!(window["useHttpsScheme"], json!(true), "{}", window["label"]);
    }
    for policy in ["csp", "devCsp"] {
        let connect = config["app"]["security"][policy]["connect-src"].as_str().expect("a text");
        assert!(!connect.contains("http://ipc.localhost"), "{policy} allows the http address");
    }
}

/// A debugging port lets any program on the machine drive the window, and a net log names every
/// address the browser asked for, so no shipped window may have either. The browser's arguments
/// are the only way to get them. The configuration names none, and the one place in the shell
/// that adds these two is compiled into debug builds alone.
#[test]
fn no_shipped_window_opens_a_debugging_port_or_writes_a_net_log() {
    let config = parse(CONFIG);
    for window in config["app"]["windows"].as_array().expect("a list of windows") {
        assert!(window.get("additionalBrowserArgs").is_none());
    }
    assert!(!CONFIG.contains("remote-debugging"));
    assert!(!CONFIG.contains("log-net-log"));

    let mut parts = SHELL.split("fn dev_browser(");
    let before = parts.next().expect("the text before the switches").trim_end();
    assert!(before.ends_with("#[cfg(debug_assertions)]"), "the switches are for debug builds");
    let switches = parts.next().expect("the switches themselves").trim_end();
    assert!(switches.ends_with("#[cfg(not(debug_assertions))]"), "a release build has a stand-in");
    let stand_in = parts.next().expect("the stand-in");
    assert!(stand_in.starts_with("_arguments: &mut String) {}"), "the stand-in adds nothing");
    for argument in ["--remote-debugging-port", "--log-net-log"] {
        assert_eq!(switches.matches(argument).count(), 1, "{argument} is added by a switch");
        assert_eq!(SHELL.matches(argument).count(), 1, "{argument} is named nowhere else");
    }
    assert_eq!(SHELL.matches("additional_browser_args").count(), 1, "set in one place");
}

/// The browser under the windows is told to look up no name, so that nothing a page asks for
/// can leave through it. Only a build that loads its pages from the page server may look up
/// that server's name, and every window is kept on Orca's own pages.
#[test]
fn the_browser_looks_up_no_name_and_the_windows_stay_on_their_pages() {
    let rule = r#"" --host-resolver-rules=\"MAP * ~NOTFOUND\"";"#;
    let with_page_server = r#"" --host-resolver-rules=\"MAP * ~NOTFOUND , EXCLUDE localhost\"";"#;
    assert_eq!(SHELL.matches(rule).count(), 1, "the rule for a shipped build");
    assert_eq!(SHELL.matches(with_page_server).count(), 1, "the rule for a development build");
    assert_eq!(SHELL.matches("EXCLUDE").count(), 1, "one exception, in one place");
    assert_eq!(
        SHELL.matches("if cfg!(dev) { NO_NAMES_BUT_THE_PAGE_SERVER } else { NO_NAMES }").count(),
        1,
        "the exception is for a build that uses the page server"
    );
    assert_eq!(SHELL.matches(".plugin(own_pages())").count(), 1, "the guard is installed");
    assert_eq!(
        SHELL.matches("own_page(url, cfg!(dev))").count(),
        1,
        "and asks about every address"
    );
}

/// The installer registers one link scheme for Orca and no other. Windows then starts Orca
/// with the address as an argument, and the shell takes it only when the invitation grammar
/// accepts it (`opened_link` in the shell, with its own test).
#[test]
fn the_installer_registers_the_orca_scheme_and_no_other() {
    let config = parse(CONFIG);
    let expected = json!({ "deep-link": { "desktop": { "schemes": ["orca"] } } });
    assert_eq!(config["plugins"], expected);
}

#[test]
fn every_command_is_registered_permitted_and_granted_once() {
    let registered = set(list_after(SHELL, "generate_handler!")
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty()));
    let permitted = set(list_after(BUILD_SCRIPT, "const COMMANDS: &[&str] =")
        .split(',')
        .map(|name| name.trim().trim_matches('"'))
        .filter(|name| !name.is_empty()));
    let granted = set(SPLASH_COMMANDS.iter().chain(MAIN_COMMANDS).copied());

    assert_eq!(granted.len(), SPLASH_COMMANDS.len() + MAIN_COMMANDS.len(), "granted twice");
    assert_eq!(registered, permitted, "src/lib.rs and build.rs name different commands");
    assert_eq!(permitted, granted, "a command no window may call, or a grant for no command");
}

#[test]
fn each_page_calls_what_it_is_granted_and_nothing_else() {
    let mut callers = BTreeSet::new();
    for (name, source) in interface_sources() {
        if name.ends_with(".test.ts") || !source.contains("@tauri-apps/api/core") {
            continue;
        }
        let commands = match name.as_str() {
            SPLASH_PAGE => SPLASH_COMMANDS,
            MAIN_PAGE => MAIN_COMMANDS,
            other => panic!("{other} calls the shell, which only two files may do"),
        };
        assert_eq!(invoked(&source), set(commands.iter().copied()), "{name}");
        callers.insert(name);
    }
    assert_eq!(callers, set([SPLASH_PAGE, MAIN_PAGE]));
}
