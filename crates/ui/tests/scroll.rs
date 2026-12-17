// <wtl> project: orca | file: crates/ui/tests/scroll.rs | author: watchthelight </wtl>
//! A scrolling region cuts what is in it at its edge and moves it by the scroll: the pointer,
//! the list of controls and a search by name all follow the move.

use orca_ui::anim::key;
use orca_ui::sk;
use orca_ui::text::Fonts;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Node, Tree};

/// A region 100 pixels square holding a column 300 tall, with a control at 150 down.
fn region(scroll: f32) -> Tree {
    let control = Node::new(Style {
        position: Position::Absolute,
        inset: Rect { left: length(10.0), top: length(150.0), right: auto(), bottom: auto() },
        size: Size { width: length(30.0), height: length(20.0) },
        ..Style::default()
    })
    .name("control")
    .key(key("scroll.control"));
    let column = Node::new(Style {
        position: Position::Relative,
        size: Size { width: length(100.0), height: length(300.0) },
        ..Style::default()
    })
    .child(control);
    let root = Node::new(Style {
        size: Size { width: length(200.0), height: length(200.0) },
        ..Style::default()
    })
    .child(
        Node::new(Style {
            size: Size { width: length(100.0), height: length(100.0) },
            ..Style::default()
        })
        .name("region")
        .scrolls(scroll)
        .child(column),
    );
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, 200.0, 200.0).expect("the tree is laid out");
    tree
}

#[test]
fn a_control_reached_by_command_only_is_marked_for_tab_to_pass() {
    let plain = Node::new(Style::default()).name("plain").key(key("tab.plain"));
    let quiet = Node::new(Style::default()).name("quiet").key(key("tab.quiet")).command_focus();
    let root = Node::new(Style {
        size: Size { width: length(100.0), height: length(100.0) },
        ..Style::default()
    })
    .child(plain)
    .child(quiet);
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, 100.0, 100.0).expect("the tree is laid out");
    let controls = tree.controls();
    let by = |name: &str| controls.iter().find(|c| c.name == name).expect("a control");
    assert!(!by("plain").untab);
    assert!(by("quiet").untab);
}

#[test]
fn a_region_at_its_top_cuts_what_is_below() {
    let tree = region(0.0);
    // The control is at 150 down: outside the region, so the pointer does not find it.
    assert_eq!(tree.hit(sk::Point::new(20.0, 160.0)).key, None);
    let at = tree.find("control").expect("the control is in the tree");
    assert_eq!(at.top, 150.0);
}

#[test]
fn a_scrolled_region_moves_what_is_in_it() {
    let tree = region(100.0);
    let at = tree.find("control").expect("the control is in the tree");
    assert_eq!(at.top, 50.0);
    assert_eq!(tree.hit(sk::Point::new(20.0, 60.0)).key, Some(key("scroll.control")));
    // Where the control used to be, there is nothing, and below the region's edge neither.
    assert_eq!(tree.hit(sk::Point::new(20.0, 160.0)).key, None);
    let controls = tree.controls();
    assert_eq!(controls.len(), 1);
    assert_eq!(controls[0].rect.top, 50.0);
}

#[test]
fn the_window_finds_a_named_region_and_places_it() {
    let mut tree = region(0.0);
    let regions = tree.regions();
    assert_eq!(regions.len(), 1);
    // The column is 300 tall in a region of 100.
    assert_eq!(regions[0].max, 200.0);
    assert_eq!(regions[0].key, key("region"));
    tree.scroll_to(|at, max| {
        assert_eq!(at, key("region"));
        max
    });
    let at = tree.find("control").expect("the control is in the tree");
    assert_eq!(at.top, -50.0);
    // The region's own place does not move with what is in it.
    assert_eq!(tree.regions()[0].rect.top, 0.0);
}
