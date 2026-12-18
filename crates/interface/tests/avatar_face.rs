// <wtl> project: orca | file: crates/interface/tests/avatar_face.rs | author: watchthelight </wtl>
//! How an avatar shows a person's picture (widgets.rs, `avatar_face`), as ui/Avatar.svelte of
//! 2.5.6 does: a picture that comes after the disc fades in over the bare disc, linear over
//! `motion::duration::STATE`; one that is there from the start is simply there; one that
//! replaces another, or goes away, cross-fades (0027). `away` dims the whole of it.

use std::time::{Duration, Instant};

use orca_interface::controls::Ui;
use orca_interface::motion::duration::STATE;
use orca_interface::pod::{Faces, PodView};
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

/// One frame of an avatar `at_ms` after the start, with the picture given.
fn frame_of(
    fonts: &Fonts,
    tweens: &mut Tweens,
    start: Instant,
    at_ms: u64,
    id: &str,
    shown: Option<&sk::Image>,
    away: bool,
) -> Node {
    tweens.frame(start + Duration::from_millis(at_ms));
    let mut commands = Vec::new();
    let mut frame = Frame::still(fonts, tweens, (400.0, 300.0), 1.0, &mut commands);
    let theme = Theme::of(&sky_at(30.0));
    let mut ui = Ui { fonts, theme, frame: &mut frame };
    avatar_face(&mut ui, id, "Sage", 120.0, 32.0, shown, away, true)
}

/// The picture layer's opacity, or none when the avatar is the letter's disc alone.
fn face(node: &Node) -> Option<f32> {
    node.children.iter().find(|c| c.item.name == "avatar-picture").map(|c| c.item.look.opacity)
}

#[test]
fn a_picture_that_is_there_from_the_start_is_simply_there() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let a = picture(200);
    let node = frame_of(&fonts, &mut tweens, start, 0, "face-start", Some(&a), false);
    assert_eq!(face(&node), Some(1.0));
}

#[test]
fn a_picture_that_comes_later_fades_in_linearly_over_the_state_time() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let a = picture(200);
    let bare = frame_of(&fonts, &mut tweens, start, 0, "face-late", None, false);
    assert_eq!(face(&bare), None, "the letter's disc alone");
    let at_once = frame_of(&fonts, &mut tweens, start, 10, "face-late", Some(&a), false);
    assert!(face(&at_once).is_some_and(|o| o < 0.1));
    let half = frame_of(
        &fonts,
        &mut tweens,
        start,
        10 + u64::from(STATE) / 2,
        "face-late",
        Some(&a),
        false,
    );
    let mid = face(&half).expect("the picture");
    assert!((mid - 0.5).abs() < 0.05, "linear: {mid}");
    let done = frame_of(
        &fonts,
        &mut tweens,
        start,
        10 + u64::from(STATE) + 20,
        "face-late",
        Some(&a),
        false,
    );
    assert_eq!(face(&done), Some(1.0));
}

#[test]
fn a_picture_that_replaces_another_cross_fades_with_the_old_one_whole_beneath() {
    // Since 2026-12-17 (docs/decisions/0027-liminal-profile-sync.md, "Co-fronting picture") a
    // changed picture is a cross-fade, not the cut 2.5.6 makes; tests/avatar_fade.rs has the rest.
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let (a, b) = (picture(200), picture(20));
    frame_of(&fonts, &mut tweens, start, 0, "face-swap", Some(&a), false);
    let after = frame_of(&fonts, &mut tweens, start, 10, "face-swap", Some(&b), false);
    assert_eq!(face(&after), Some(1.0), "the old picture, whole");
    assert_eq!(after.children.len(), 3, "the disc, the old picture and the new one fading in");
}

#[test]
fn a_picture_that_goes_away_fades_out_over_the_letter() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let a = picture(200);
    frame_of(&fonts, &mut tweens, start, 0, "face-gone", Some(&a), false);
    let after = frame_of(&fonts, &mut tweens, start, 10, "face-gone", None, false);
    assert!(face(&after).is_some_and(|o| o > 0.5), "still there, fading out");
    let done =
        frame_of(&fonts, &mut tweens, start, 10 + u64::from(STATE) + 20, "face-gone", None, false);
    assert!(done.children.is_empty(), "the disc itself, with its letter");
}

#[test]
fn away_dims_the_picture_with_the_disc() {
    let fonts = Fonts::new().expect("fonts");
    let (mut tweens, start) = (Tweens::default(), Instant::now());
    let a = picture(200);
    let with = frame_of(&fonts, &mut tweens, start, 0, "face-away", Some(&a), true);
    assert_eq!(with.item.look.opacity, 0.45);
    let without = frame_of(&fonts, &mut tweens, start, 0, "face-away-none", None, true);
    assert_eq!(without.item.look.opacity, 0.45);
}

#[test]
fn faces_are_equal_when_they_hold_the_very_same_images() {
    let a = picture(10);
    let same = Faces([(0, a.clone())].into());
    let again = Faces([(0, a)].into());
    assert_eq!(same, again);
    assert_ne!(same, Faces([(0, picture(10))].into()), "another image of the same pixels");
    assert_ne!(same, Faces::default());
    assert!(same.of(0).is_some() && same.of(1).is_none());
    assert_eq!(PodView::default().faces, Faces::default());
}
