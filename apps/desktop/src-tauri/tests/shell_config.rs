// <wtl> project: orca | file: apps/desktop/src-tauri/tests/shell_config.rs | author: watchthelight </wtl>
//! Pins what the two windows are and what each of them may ask of the shell.
//!
//! These are settings, so nothing else fails when one of them drifts. A command left out of
//! `build.rs` cannot be called by any window. A grant in the wrong file hands a window a command
//! it has no use for. A looser content policy ships without a compile error. Each table below is
//! the intended state, and a change to it has to be made here as well.

use std::collections::BTreeSet;

use serde_json::{Value, json};

const CONFIG: &str = include_str!("../tauri.conf.json");
const SPLASH_GRANTS: &str = include_str!("../capabilities/splash.json");
const MAIN_GRANTS: &str = include_str!("../capabilities/main.json");
const BUILD_SCRIPT: &str = include_str!("../build.rs");
const SHELL: &str = include_str!("../src/lib.rs");
const SPLASH_HTML: &str = include_str!("../../splash.html");
const SPLASH_PAGE: &[&str] = &[include_str!("../../src/splash/splash.ts")];
const MAIN_PAGE: &[&str] =
    &[include_str!("../../src/main.ts"), include_str!("../../src/App.svelte")];

/// The commands each window may call. No command is granted to both.
const SPLASH_COMMANDS: &[&str] = &["startup_state", "splash_painted", "quit_app"];
const MAIN_COMMANDS: &[&str] = &["interface_ready", "app_info"];

/// What each window may ask of Tauri itself. Both hear events from the shell. Only the main
/// window ever stops listening, and only the loading window, which has no title bar, is moved
/// by its page.
const SPLASH_CORE: &[&str] = &["core:event:allow-listen", "core:window:allow-start-dragging"];
const MAIN_CORE: &[&str] = &["core:event:allow-listen", "core:event:allow-unlisten"];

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

/// Every command name a page passes to `invoke`.
fn invoked(sources: &[&str]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for source in sources {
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
    }
    names
}

#[test]
fn the_loading_window_comes_first_and_the_main_window_waits() {
    let config = parse(CONFIG);
    let windows = config["app"]["windows"].as_array().expect("a list of windows");
    let labels: Vec<&str> =
        windows.iter().map(|window| window["label"].as_str().expect("a label")).collect();
    assert_eq!(labels, ["splash", "main"]);

    // A missing `create` or `visible` means true: Tauri creates and shows the window at launch,
    // so a click on the icon is answered at once.
    let splash = &windows[0];
    assert_ne!(splash["create"], json!(false));
    assert_ne!(splash["visible"], json!(false));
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
        "img-src": "'self' data:",
        "font-src": "'self'",
        "connect-src": "ipc: http://ipc.localhost",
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

/// The loading window has no title bar. Its page offers itself as the handle, and that only
/// works with the grant.
#[test]
fn the_loading_window_can_be_moved() {
    let config = parse(CONFIG);
    assert_eq!(config["app"]["windows"][0]["decorations"], json!(false));
    assert!(SPLASH_HTML.contains("data-tauri-drag-region=\"deep\""));
    let granted = strings(&parse(SPLASH_GRANTS)["permissions"]);
    assert!(granted.contains("core:window:allow-start-dragging"));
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
    assert_eq!(invoked(SPLASH_PAGE), set(SPLASH_COMMANDS.iter().copied()));
    assert_eq!(invoked(MAIN_PAGE), set(MAIN_COMMANDS.iter().copied()));
}
