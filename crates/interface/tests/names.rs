// <wtl> project: orca | file: crates/interface/tests/names.rs | author: watchthelight </wtl>
//! The names the screen reader (and the pacing driver, scripts/probes/pace-drive.ps1, which
//! finds controls through UI Automation by name) is given, drawn off screen: a control that is
//! there but see-through until a row is pointed at (the actions of a found track) still has its
//! name, as the button of a hidden `opacity: 0` is in 2.5.6's page.

use orca_interface::lab;
use orca_ui::anim::Tweens;
use orca_ui::text::Fonts;
use orca_ui::tree::Tree;
use orca_ui::window::Frame;

/// The names of the controls of a laboratory state, at rest.
fn names(state: &str) -> Vec<String> {
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
    let root = lab::build(&mut frame, &fonts, state, 30.0).expect("a laboratory state");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, 1100.0, 740.0).expect("the tree is laid out");
    tree.controls().into_iter().filter_map(|control| control.access.map(|(_, name)| name)).collect()
}

fn has(state: &str, wanted: &[&str]) {
    let found = names(state);
    for name in wanted {
        assert!(found.iter().any(|n| n == name), "{state}: no control named {name:?} in {found:?}");
    }
}

#[test]
fn a_found_tracks_buttons_have_their_names_before_the_row_is_pointed_at() {
    has("add-found", &["Add", "Play next"]);
}

#[test]
fn the_names_the_pacing_driver_uses_are_there() {
    has("home", &["Create a Pod"]);
    has("playing", &["Add tracks", "Next"]);
    has("add", &["Search or paste a track link", "Close"]);
}

#[test]
fn larger_text_leaves_next_and_mute_separate() {
    let fonts = Fonts::new().expect("fonts");
    for scale in [1.0, 1.2, 1.25] {
        let size = (1100.0 / scale, 750.0 / scale);
        let mut tweens = Tweens::default();
        let mut commands = Vec::new();
        let mut frame = Frame::still(&fonts, &mut tweens, size, scale, &mut commands);
        let root = lab::build(&mut frame, &fonts, "lyrics-none", 30.0).expect("Pod");
        let mut tree = Tree::new(root).expect("tree");
        tree.layout(&fonts, size.0, size.1).expect("layout");
        let next = tree.find("next").expect("next");
        let mute = tree.find("mute").expect("mute");
        assert!(next.right + 6.0 <= mute.left, "{scale}: {next:?} {mute:?}");
        assert!(tree.find("volume").expect("volume").width() >= 100.0);
    }
}

/// The control of a laboratory state that has this name: whether it is announced as off, and the
/// description a screen reader gives it.
fn control(state: &str, wanted: &str) -> (bool, Option<String>) {
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
    let root = lab::build(&mut frame, &fonts, state, 30.0).expect("a laboratory state");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, 1100.0, 740.0).expect("the tree is laid out");
    let found = tree
        .controls()
        .into_iter()
        .find(|c| c.access.as_ref().is_some_and(|(_, name)| name == wanted))
        .unwrap_or_else(|| panic!("{state}: no control named {wanted:?}"));
    assert!(!found.disabled, "the button stays in the tab order");
    (found.speech.off, found.speech.description.clone())
}

#[test]
fn balance_is_disabled_for_a_screen_reader_and_says_why_when_nothing_is_to_balance() {
    // Found live in a window on 2026-12-17: the button was drawn dim, with its reason as a
    // tooltip, and UI Automation still called it enabled with no description.
    let (disabled, why) = control("queue-balanced", "Balance");
    assert!(disabled, "an off Balance is disabled");
    assert_eq!(why.as_deref(), Some("Everyone already has equal turns."));
    let (disabled, why) = control("queue-balance", "Balance");
    assert!(!disabled, "an uneven queue can be balanced");
    assert_eq!(why, None);
}
