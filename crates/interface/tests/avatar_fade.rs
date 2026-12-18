// <wtl> project: orca | file: crates/interface/tests/avatar_fade.rs | author: watchthelight </wtl>
//! How an avatar's picture changes (widgets.rs, `avatar_face`): the old picture stays whole
//! under the new one while that fades in over `motion::duration::STATE`, linear, with nothing
//! moving; reduced motion makes the change at once. Seats, Pod Chat and Friends draw their
//! pictures through it.

use std::time::{Duration, Instant};

use orca_interface::controls::Ui;
use orca_interface::motion::duration::STATE;
use orca_interface::sky::sky_at;
use orca_interface::theme::Theme;
use orca_interface::widgets::avatar_face;
use orca_ui::anim::Tweens;
use orca_ui::sk;
use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

fn picture(red: u8) -> sk::Image {
    let mut surface = sk::surfaces::raster_n32_premul((8, 8)).expect("a surface");
    surface.canvas().clear(sk::Color::from_rgb(red, 40, 40));
    surface.image_snapshot()
}

/// One frame of an avatar at `at` after the start, with the picture given.
fn frame_of(
    fonts: &Fonts,
    tweens: &mut Tweens,
    start: Instant,
    at_ms: u64,
    id: &str,
    shown: Option<&sk::Image>,
) -> Node {
    tweens.frame(start + Duration::from_millis(at_ms));
    let mut commands = Vec::new();
    let mut frame = Frame::still(fonts, tweens, (400.0, 300.0), 1.0, &mut commands);
    let theme = Theme::of(&sky_at(30.0));
    let mut ui = Ui { fonts, theme, frame: &mut frame };
    avatar_face(&mut ui, id, "Sage", 120.0, 32.0, shown, false, true)
}

/// The opacities of the pictures in the avatar, bottom to top (the disc is the first child).
fn layers(node: &Node) -> Vec<f32> {
    node.children.iter().skip(1).map(|child| child.item.look.opacity).collect()
}

#[test]
fn a_picture_that_is_there_from_the_start_is_simply_there() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let a = picture(200);
    let node = frame_of(&fonts, &mut tweens, start, 0, "fade-start", Some(&a));
    assert_eq!(layers(&node), vec![1.0]);
}

#[test]
fn a_new_picture_fades_in_over_the_old_one_which_stays_whole_beneath() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let (a, b) = (picture(200), picture(20));
    frame_of(&fonts, &mut tweens, start, 0, "fade-swap", Some(&a));
    let at_change = frame_of(&fonts, &mut tweens, start, 10, "fade-swap", Some(&b));
    assert_eq!(layers(&at_change), vec![1.0, 0.0], "old whole, new not yet there");
    let halfway =
        frame_of(&fonts, &mut tweens, start, 10 + u64::from(STATE) / 2, "fade-swap", Some(&b));
    let mid = layers(&halfway);
    assert_eq!(mid.len(), 2);
    assert_eq!(mid[0], 1.0, "the old picture is not dimmed: no dip through the disc");
    assert!((mid[1] - 0.5).abs() < 0.02, "linear: {}", mid[1]);
    assert!(tweens.moving(), "another frame is wanted while it goes");
    let done =
        frame_of(&fonts, &mut tweens, start, 10 + u64::from(STATE) + 40, "fade-swap", Some(&b));
    assert_eq!(layers(&done), vec![1.0], "only the new picture is left");
}

#[test]
fn nothing_slides_the_pictures_stay_in_one_place() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let (a, b) = (picture(200), picture(20));
    frame_of(&fonts, &mut tweens, start, 0, "fade-still", Some(&a));
    let during = frame_of(&fonts, &mut tweens, start, 60, "fade-still", Some(&b));
    let places: Vec<_> =
        during.children.iter().skip(1).map(|c| format!("{:?}", c.style.inset)).collect();
    assert_eq!(places.len(), 2);
    assert_eq!(places[0], places[1], "the two pictures are in the same place");
    assert!(
        during
            .children
            .iter()
            .skip(1)
            .all(|c| format!("{:?}", c.style.position).contains("Absolute"))
    );
}

#[test]
fn the_same_picture_again_does_not_start_a_fade() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let a = picture(200);
    frame_of(&fonts, &mut tweens, start, 0, "fade-same", Some(&a));
    let again = frame_of(&fonts, &mut tweens, start, 30, "fade-same", Some(&a.clone()));
    assert_eq!(layers(&again), vec![1.0]);
}

#[test]
fn a_picture_taken_away_fades_out_over_the_letter() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let a = picture(200);
    frame_of(&fonts, &mut tweens, start, 0, "fade-out", Some(&a));
    let begun = frame_of(&fonts, &mut tweens, start, 10, "fade-out", None);
    assert_eq!(layers(&begun), vec![1.0]);
    let halfway = frame_of(&fonts, &mut tweens, start, 10 + u64::from(STATE) / 2, "fade-out", None);
    let mid = layers(&halfway);
    assert!((mid[0] - 0.5).abs() < 0.02, "{mid:?}");
    let done = frame_of(&fonts, &mut tweens, start, 10 + u64::from(STATE) + 40, "fade-out", None);
    assert!(layers(&done).is_empty(), "the letter's disc alone");
}

#[test]
fn a_picture_that_arrives_after_the_disc_fades_in_over_it() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let a = picture(200);
    let bare = frame_of(&fonts, &mut tweens, start, 0, "fade-late", None);
    assert!(layers(&bare).is_empty());
    let begun = frame_of(&fonts, &mut tweens, start, 10, "fade-late", Some(&a));
    assert_eq!(layers(&begun), vec![0.0]);
    let done =
        frame_of(&fonts, &mut tweens, start, 10 + u64::from(STATE) + 40, "fade-late", Some(&a));
    assert_eq!(layers(&done), vec![1.0]);
}

#[test]
fn reduced_motion_changes_the_picture_at_once() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    tweens.reduced = true;
    let (a, b) = (picture(200), picture(20));
    frame_of(&fonts, &mut tweens, start, 0, "fade-reduced", Some(&a));
    let changed = frame_of(&fonts, &mut tweens, start, 10, "fade-reduced", Some(&b));
    assert_eq!(layers(&changed), vec![1.0], "the new one is whole at once, the old gone");
    assert!(!tweens.moving());
    let next = frame_of(&fonts, &mut tweens, start, 20, "fade-reduced", Some(&b));
    assert_eq!(layers(&next), vec![1.0]);
}

#[test]
fn the_duration_is_the_state_token() {
    assert_eq!(STATE, 150);
}
