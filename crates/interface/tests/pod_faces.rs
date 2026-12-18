// <wtl> project: orca | file: crates/interface/tests/pod_faces.rs | author: watchthelight </wtl>
//! The Pod's screens draw people's pictures as 2.5.6 does (People.svelte, Chat.svelte,
//! Invite.svelte: `<Avatar picture={pictureOf(view, id)}>`): the people row in all its forms
//! (a crowded one shows the picture alone), Pod Chat beside a run of lines, and the seats.
//! A person with no picture keeps the initial on their color.

use orca_interface::controls::Ui;
use orca_interface::field::Field;
use orca_interface::lab::fixture;
use orca_interface::pod::{ChatLine, Faces, Participant, PodView};
use orca_interface::screens::invite::invite;
use orca_interface::screens::pod::chat::chat;
use orca_interface::screens::pod::people::{Row, people};
use orca_interface::sky::sky_at;
use orca_interface::theme::Theme;
use orca_ui::anim::Tweens;
use orca_ui::sk;
use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

fn image(red: u8) -> sk::Image {
    let mut surface = sk::surfaces::raster_n32_premul((12, 8)).expect("a surface");
    surface.canvas().clear(sk::Color::from_rgb(red, 90, 40));
    surface.image_snapshot()
}

/// How many pictures a tree draws.
fn pictures(node: &Node) -> usize {
    usize::from(node.item.name == "avatar-picture")
        + node.children.iter().map(pictures).sum::<usize>()
}

/// How many person's names a tree draws as text of the row (`person-text`).
fn texts(node: &Node) -> usize {
    usize::from(node.item.name == "person-text") + node.children.iter().map(texts).sum::<usize>()
}

fn with<R>(draw: impl FnOnce(&mut Ui) -> R) -> R {
    // Each drawing stands alone: no picture of an earlier one is left to fade out.
    orca_interface::widgets::forget_shown();
    let fonts = Fonts::new().expect("fonts");
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, (900.0, 700.0), 1.0, &mut commands);
    let theme = Theme::of(&sky_at(30.0));
    let mut ui = Ui { fonts: &fonts, theme, frame: &mut frame };
    draw(&mut ui)
}

fn crowd(view: &mut PodView, to: usize) {
    let first: Participant = view.guests[0].clone();
    while view.guests.len() + 1 < to {
        let mut next = first.clone();
        next.id = view.guests.len() as u8 + 1;
        next.name = format!("Guest {}", next.id);
        view.guests.push(next);
    }
}

#[test]
fn the_people_row_draws_the_picture_of_each_person_who_has_one() {
    let mut view = fixture("playing");
    assert_eq!(view.guests.len(), 1);
    let bare = with(|ui| pictures(&people(ui, &view, &Row::default())));
    assert_eq!(bare, 0);
    view.faces = Faces([(0, image(200)), (1, image(30))].into());
    let drawn = with(|ui| people(ui, &view, &Row::default()));
    assert_eq!(pictures(&drawn), 2);
    assert_eq!(texts(&drawn), 2, "name and line stay beside the pictures");
    // Only the host has one: the guest keeps the initial.
    view.faces = Faces([(0, image(200))].into());
    assert_eq!(with(|ui| pictures(&people(ui, &view, &Row::default()))), 1);
}

#[test]
fn a_crowded_row_shows_the_pictures_alone() {
    let mut view = fixture("playing");
    crowd(&mut view, 5);
    view.faces = Faces((0..5).map(|seat| (seat, image(40 * seat))).collect());
    let drawn = with(|ui| people(ui, &view, &Row::default()));
    assert_eq!(pictures(&drawn), 5);
    assert_eq!(texts(&drawn), 0, "the name and line are the pointer's");
}

#[test]
fn pod_chat_draws_the_picture_beside_each_run_of_lines() {
    let mut view = fixture("playing");
    view.chat_on = true;
    view.chat = [(1, "one"), (0, "two"), (0, "three")]
        .into_iter()
        .zip(1..)
        .map(|((who, text), n)| ChatLine { n, who, text: text.into(), at: 0 })
        .collect();
    let runs = |view: &PodView| {
        let mut who: Vec<_> = view.chat.iter().map(|line| line.who).collect();
        who.dedup();
        who.len()
    };
    view.faces = Faces([(0, image(200)), (1, image(30))].into());
    let drawn = with(|ui| chat(ui, &view, &mut Field::new(""), 400.0));
    assert_eq!(pictures(&drawn), runs(&view));
    view.faces = Faces::default();
    assert_eq!(with(|ui| pictures(&chat(ui, &view, &mut Field::new(""), 400.0))), 0);
}

#[test]
fn the_seats_of_the_invitation_draw_the_pictures_too() {
    let mut view = fixture("host-waiting");
    view.faces = Faces([(0, image(200))].into());
    let drawn = with(|ui| invite(ui, &view, None));
    assert_eq!(pictures(&drawn), 1);
}
