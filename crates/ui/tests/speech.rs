// <wtl> project: orca | file: crates/ui/tests/speech.rs | author: watchthelight </wtl>
//! What a screen reader is told beyond a role and a name: a description, a live region, the
//! on or off of a toggle, a value in words and open or shut. A box with words and no key is a
//! note, told of and not reached.

use accesskit::Role;
use orca_ui::anim::key;
use orca_ui::text::Fonts;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Live, Node, Tree};

fn small(name: &'static str) -> Node {
    Node::new(Style {
        size: Size { width: length(30.0), height: length(20.0) },
        ..Style::default()
    })
    .name(name)
}

fn tree() -> Tree {
    let row = small("row")
        .key(key("speech.row"))
        .access(Role::ListItem, "Blue hour")
        .description("Enter plays the track now.")
        .toggled(true)
        .value_text("2 of 5")
        .expanded(false);
    let said = small("said").inert().access(Role::Status, "Move cancelled").live(Live::Polite);
    let hidden = small("adder").inert().access(Role::Label, "Added by Sam");
    let root = Node::new(Style {
        size: Size { width: length(200.0), height: length(200.0) },
        ..Style::default()
    })
    .children([row, said, hidden]);
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, 200.0, 200.0).expect("the tree is laid out");
    tree
}

#[test]
fn a_control_carries_what_it_is_told_to_say() {
    let controls = tree().controls();
    assert_eq!(controls.len(), 1);
    let speech = &controls[0].speech;
    assert_eq!(speech.description.as_deref(), Some("Enter plays the track now."));
    assert_eq!(speech.toggled, Some(true));
    assert_eq!(speech.value_text.as_deref(), Some("2 of 5"));
    assert_eq!(speech.expanded, Some(false));
    assert_eq!(speech.live, None);
}

#[test]
fn words_without_a_key_are_notes_and_a_live_region_is_one() {
    let notes = tree().notes();
    let said: Vec<(&str, Option<Live>)> = notes
        .iter()
        .map(|note| {
            (note.access.as_ref().map_or("", |(_, label)| label.as_str()), note.speech.live)
        })
        .collect();
    assert_eq!(said, [("Move cancelled", Some(Live::Polite)), ("Added by Sam", None)]);
    // They are not stops of the keyboard and have keys of their own.
    assert!(notes.iter().all(|note| !note.tab));
    assert_ne!(notes[0].key, notes[1].key);
}

#[test]
fn a_box_at_opacity_nought_is_a_control_and_an_inert_one_is_not() {
    use orca_ui::tree::Look;
    // `opacity: 0` hides a box and keeps it in the page: it is named, takes Tab and a click.
    // Only `inert` (or `visibility: hidden`, `display: none`) takes it out.
    let clear = small("clear")
        .key(key("opacity.clear"))
        .access(Role::Button, "Add")
        .look(Look { opacity: 0.0, ..Look::default() });
    let gone = small("gone")
        .key(key("opacity.gone"))
        .access(Role::Button, "Gone")
        .look(Look { opacity: 0.0, ..Look::default() })
        .inert();
    let root = Node::new(Style {
        size: Size { width: length(200.0), height: length(200.0) },
        ..Style::default()
    })
    .children([clear, gone]);
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, 200.0, 200.0).expect("the tree is laid out");
    let names: Vec<_> =
        tree.controls().into_iter().filter_map(|c| c.access.map(|(_, name)| name)).collect();
    assert_eq!(names, ["Add"]);
}

#[test]
fn a_control_said_off_stays_a_control_and_is_not_disabled() {
    let off = small("off").key(key("speech.off")).access(Role::Button, "Balance").said_off(true);
    let root = Node::new(Style {
        size: Size { width: length(200.0), height: length(200.0) },
        ..Style::default()
    })
    .child(off);
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, 200.0, 200.0).expect("the tree is laid out");
    let controls = tree.controls();
    assert_eq!(controls.len(), 1, "it is still a control a press and Tab reach");
    assert!(!controls[0].disabled, "only the reader is told it is off");
    assert!(controls[0].speech.off);
}
