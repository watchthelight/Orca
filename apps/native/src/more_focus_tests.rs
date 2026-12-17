// <wtl> project: orca | file: apps/native/src/more_focus_tests.rs | author: watchthelight </wtl>
//! The rules of more_focus.rs, driven without a window.

use orca_interface::screens::settings::{self, Pane};
use orca_interface::screens::settings_panes::{Inner, page_keys};
use orca_ui::anim::{key, sub};
use orca_ui::window::Command;
use winit::keyboard::{Key as Pressed, NamedKey};

use crate::more::tests::shell;
use crate::shell::Screen;

fn tab(pane: Pane) -> orca_ui::anim::Key {
    let at = Pane::ALL.iter().position(|each| *each == pane).expect("a pane");
    sub(settings::keys::TAB, at as u64)
}

fn open(shell: &mut crate::shell::Shell) {
    shell.screen = Screen::Settings;
}

#[tokio::test]
async fn the_arrows_wrap_round_the_list_and_home_and_end_go_to_its_ends() {
    let mut shell = shell();
    open(&mut shell);
    shell.settings_pane = Pane::Profile;
    let up = Pressed::Named(NamedKey::ArrowUp);
    assert!(shell.settings_arrow(&up, Some(tab(Pane::Profile))));
    assert_eq!(shell.settings_pane, Pane::Help);
    assert!(shell.out.contains(&Command::Focus(tab(Pane::Help))));
    let down = Pressed::Named(NamedKey::ArrowDown);
    assert!(shell.settings_arrow(&down, Some(tab(Pane::Help))));
    assert_eq!(shell.settings_pane, Pane::Profile);
    assert!(shell.settings_arrow(&Pressed::Named(NamedKey::End), Some(tab(Pane::Profile))));
    assert_eq!(shell.settings_pane, Pane::Help);
    assert!(shell.settings_arrow(&Pressed::Named(NamedKey::Home), Some(tab(Pane::Help))));
    assert_eq!(shell.settings_pane, Pane::Profile);
}

#[tokio::test]
async fn an_arrow_off_the_list_or_off_settings_is_not_taken() {
    let mut shell = shell();
    let down = Pressed::Named(NamedKey::ArrowDown);
    // Settings is not on show.
    assert!(!shell.settings_arrow(&down, Some(tab(Pane::Profile))));
    open(&mut shell);
    // The focus is on something else.
    assert!(!shell.settings_arrow(&down, Some(key("somewhere.else"))));
    assert!(!shell.settings_arrow(&down, None));
}

#[tokio::test]
async fn each_category_keeps_its_own_scroll() {
    let mut shell = shell();
    open(&mut shell);
    shell.settings_pane = Pane::Profile;
    shell.more.moves.seen = vec![(key("settings-pane"), 120.0)];
    shell.switch_pane(Pane::Sky, false);
    // The one chosen has none kept: its top.
    assert!(shell.out.contains(&Command::ScrollTo(key("settings-pane"), 0.0)));
    shell.more.moves.seen = vec![(key("settings-pane"), 40.0)];
    shell.out.clear();
    shell.switch_pane(Pane::Profile, false);
    assert!(shell.out.contains(&Command::ScrollTo(key("settings-pane"), 120.0)));
    shell.out.clear();
    shell.switch_pane(Pane::Sky, false);
    assert!(shell.out.contains(&Command::ScrollTo(key("settings-pane"), 40.0)));
}

#[tokio::test]
async fn a_page_takes_the_focus_on_its_heading_and_gives_it_back_on_back() {
    let mut shell = shell();
    open(&mut shell);
    shell.settings_pane = Pane::Privacy;
    shell.more.moves.seen = vec![(key("settings-pane"), 75.0)];
    let opener = key("settings.privacy-policy");
    shell.focus_inner_opened(opener, true);
    assert!(shell.out.contains(&Command::ScrollTo(key("settings-pane"), 0.0)));
    let heading = shell.out.iter().any(
        |c| matches!(c, Command::Focus(k) | Command::FocusQuiet(k) if *k == page_keys::HEADING),
    );
    assert!(heading);
    shell.out.clear();
    shell.more.beyond.inner = Some(Inner::Privacy);
    shell.more_keys(page_keys::BACK);
    assert!(shell.more.beyond.inner.is_none());
    assert!(shell.out.contains(&Command::ScrollTo(key("settings-pane"), 75.0)));
    let back = shell
        .out
        .iter()
        .any(|c| matches!(c, Command::Focus(k) | Command::FocusQuiet(k) if *k == opener));
    assert!(back);
}

#[tokio::test]
async fn closing_settings_gives_the_focus_back_after_the_screen_has_come() {
    let mut shell = shell();
    shell.more.moves.last_pressed = Some(key("home.gear"));
    shell.more.moves.seen = vec![(key("friends"), 33.0), (key("settings-pane"), 10.0)];
    shell.focus_opened();
    shell.gaps.reduced = false;
    shell.focus_closed();
    let (due, to, scrolls, _pointer) = shell.more.moves.restore.clone().expect("a restore is due");
    assert_eq!(to, key("home.gear"));
    // The settings pane's own scroll is not given back; the screen's is.
    assert_eq!(scrolls, vec![(key("friends"), 33.0)]);
    assert!(due > std::time::Instant::now());
    assert!(shell.focus_due().is_some());
}

#[tokio::test]
async fn the_heading_is_focused_quietly_and_the_pointer_of_the_close_is_kept() {
    let mut shell = shell();
    open(&mut shell);
    shell.row.pointer = false;
    shell.focus_inner_opened(key("settings.privacy-policy"), false);
    assert!(shell.out.contains(&Command::FocusQuiet(page_keys::HEADING)));
    shell.more.moves.last_pressed = Some(key("home.gear"));
    shell.focus_opened();
    shell.row.pointer = true;
    shell.focus_closed();
    let (_, _, _, pointer) = shell.more.moves.restore.clone().expect("a restore is due");
    assert!(pointer);
}

#[tokio::test]
async fn a_shortcut_that_cannot_be_read_or_changed_says_so_under_its_box() {
    use crate::inbox::Msg;
    let mut shell = shell();
    shell.handle(Msg::ShortcutRead(Err("denied".into())));
    assert_eq!(shell.more.shortcut_notice.as_deref(), Some("Couldn't read this setting."));
    shell.handle(Msg::Shortcut(Err("denied".into())));
    assert_eq!(shell.more.shortcut_notice.as_deref(), Some("Not saved (denied). Try again."));
}
