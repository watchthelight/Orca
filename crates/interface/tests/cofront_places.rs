// <wtl> project: orca | file: crates/interface/tests/cofront_places.rs | author: watchthelight </wtl>
//! The places a person's picture shows (docs/decisions/0027, "Co-fronting picture"): the seats
//! of the invitation, the people row and Pod Chat, and Friends. Each is built from the
//! laboratory's states and the pictures in it are counted.

use orca_interface::lab;
use orca_ui::anim::Tweens;
use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

fn pictures_in(node: &Node) -> usize {
    usize::from(node.item.name == "avatar-picture")
        + node.children.iter().map(pictures_in).sum::<usize>()
}

/// The pictures drawn in a state, on a thread of its own: what an avatar showed before is kept
/// per thread (it is what a change fades from), so a state is counted as first seen.
fn count(state: &str) -> usize {
    let state = state.to_owned();
    std::thread::spawn(move || count_here(&state)).join().expect("the state is built")
}

fn count_here(state: &str) -> usize {
    let fonts = Fonts::new().expect("fonts");
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
    let root = lab::build(&mut frame, &fonts, state, 30.0).expect("a state of the laboratory");
    pictures_in(&root)
}

#[test]
fn the_seats_of_the_invitation_draw_the_pictures() {
    for n in [2, 3, 4, 6] {
        assert_eq!(count(&format!("cofront-{n}-seat")), 2, "host and guest, {n} fronting");
    }
}

#[test]
fn the_people_row_and_pod_chat_draw_the_pictures() {
    for n in [2, 3, 4, 6] {
        // The row's two seats, the two groups of lines in the chat, and the five rows of the
        // queue that the same person added (the queue draws the adder's picture since 2.6.0).
        assert_eq!(count(&format!("cofront-{n}-chat")), 9, "{n} fronting");
    }
}

#[test]
fn friends_draws_the_picture() {
    for n in [2, 3, 4, 6] {
        assert_eq!(count(&format!("cofront-{n}-friends")), 1, "{n} fronting");
    }
}

#[test]
fn a_pod_with_no_pictures_looks_as_it_did() {
    assert_eq!(count("playing&panel=chat"), 0);
    assert_eq!(count("hosting"), 0);
}
