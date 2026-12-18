// <wtl> project: orca | file: crates/interface/tests/titlebar.rs | author: watchthelight </wtl>
//! The empty part of the title bar moves the window (pace-drive.ps1, case `drag`: a press two
//! fifths across and 16 pixels down, then the pointer moves). Nothing may stand there that takes
//! the press as its own.

use orca_interface::lab;
use orca_ui::anim::Tweens;
use orca_ui::sk;
use orca_ui::text::Fonts;
use orca_ui::tree::Tree;
use orca_ui::window::Frame;

fn layout(state: &str, size: (f32, f32)) -> Tree {
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, size, 1.0, &mut commands);
    let root = lab::build(&mut frame, &fonts, state, 30.0).expect("a laboratory state");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, size.0, size.1).expect("the tree is laid out");
    tree
}

#[test]
fn the_empty_title_bar_moves_the_window() {
    for state in ["home", "playing", "join", "pod-empty"] {
        let tree = layout(state, (1100.0, 740.0));
        for y in [7.0, 16.0, 32.0, 39.0] {
            let hit = tree.hit(sk::Point::new(440.0, y));
            assert!(hit.drag && hit.key.is_none(), "{state} at {y}: {hit:?}");
        }
    }
}

#[test]
fn compact_moves_from_art_and_names_but_buttons_still_work() {
    let tree = layout("playing&compact=1", (360.0, 160.0));
    for (x, y) in [(80.0, 80.0), (180.0, 50.0), (180.0, 12.0)] {
        let hit = tree.hit(sk::Point::new(x, y));
        assert!(hit.drag && hit.key.is_none(), "{x}, {y}: {hit:?}");
    }
    for control in tree.controls() {
        let hit = tree.hit(control.rect.center());
        assert!(!hit.drag, "control {}", control.key);
    }
}
