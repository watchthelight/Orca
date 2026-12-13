// <wtl> project: orca | file: crates/session/tests/picture.rs | author: watchthelight </wtl>
//! Pictures between the two sessions: who may speak for whose seat.

mod support;

use orca_protocol::{GuestMessage, HostMessage, ParticipantId, Picture, PictureBytes, close};
use orca_session::{Finish, HostEffect, HostOutput, Stage};
use support::{Manners, world::World};

fn image(fill: u8) -> PictureBytes {
    let mut bytes = b"RIFF\x10\x00\x00\x00WEBPVP8 ".to_vec();
    bytes.extend_from_slice(&[fill; 8]);
    PictureBytes::new(bytes).expect("a valid picture")
}

fn joined() -> World {
    let mut world = World::new(Manners::LIKE_SPOTIFY, Manners::LIKE_TIDAL);
    world.join();
    world
}

fn closes_with_violation(effects: &[HostEffect]) -> bool {
    effects.iter().any(
        |e| matches!(e, HostEffect::Session(HostOutput::Close(_, c)) if *c == close::VIOLATION),
    )
}

#[test]
fn a_guest_picture_is_kept_by_the_host_and_can_be_removed() {
    let mut world = joined();
    let picture = Picture { of: ParticipantId::Guest, image: Some(image(3)) };
    world.host.receive(world.now, ParticipantId::Guest, GuestMessage::Picture(picture));
    assert_eq!(world.host.session().picture_of(ParticipantId::Guest), Some(&image(3)));
    let empty = Picture { of: ParticipantId::Guest, image: None };
    world.host.receive(world.now, ParticipantId::Guest, GuestMessage::Picture(empty));
    assert_eq!(world.host.session().picture_of(ParticipantId::Guest), None);
}

#[test]
fn a_guest_that_speaks_for_the_host_breaks_the_protocol() {
    let mut world = joined();
    let picture = Picture { of: ParticipantId::Host, image: Some(image(3)) };
    let effects =
        world.host.receive(world.now, ParticipantId::Guest, GuestMessage::Picture(picture));
    assert!(closes_with_violation(&effects), "{effects:?}");
    assert!(!world.host.session().here(ParticipantId::Guest));
    assert_eq!(world.host.session().picture_of(ParticipantId::Guest), None);
}

#[test]
fn a_host_that_speaks_for_the_guest_breaks_the_protocol() {
    let mut world = joined();
    let picture = Picture { of: ParticipantId::Guest, image: Some(image(4)) };
    world.guest.receive(world.guest_now(), HostMessage::Picture(picture));
    assert_eq!(world.guest.session().stage(), Stage::Over(Finish::Violation));
    assert_eq!(world.guest.session().host_picture(), None);
}

#[test]
fn a_guest_stores_the_host_picture() {
    let mut world = joined();
    let picture = Picture { of: ParticipantId::Host, image: Some(image(9)) };
    world.guest.receive(world.guest_now(), HostMessage::Picture(picture));
    assert_eq!(world.guest.session().host_picture(), Some(&image(9)));
}
