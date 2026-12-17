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

fn hit_at(state: &str) -> orca_ui::tree::Hit {
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
    let root = lab::build(&mut frame, &fonts, state, 30.0).expect("a laboratory state");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, 1100.0, 740.0).expect("the tree is laid out");
    tree.hit(sk::Point::new(440.0, 16.0))
}

#[test]
fn the_empty_title_bar_moves_the_window() {
    for state in ["home", "playing", "join", "pod-empty"] {
        let hit = hit_at(state);
        assert!(hit.drag && hit.key.is_none(), "{state}: {hit:?}");
    }
}
