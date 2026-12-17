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
