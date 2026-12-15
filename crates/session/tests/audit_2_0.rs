// <wtl> project: orca | file: crates/session/tests/audit_2_0.rs | author: watchthelight </wtl>
//! Reproductions for docs/design/audit-2.0.md: an Orca 1.9 guest speaks protocol minor 2 and a
//! host of minor 3 must refuse it with `version`, as the shipped test does for minor 1.
//! Simulation only: no 1.9 program ran.

mod support;

use orca_protocol::{GuestMessage, MIN_MINOR, MINOR, RefuseReason};
use orca_session::Door;
use support::{Manners, world::World};

#[test]
fn a_guest_of_minor_two_is_refused_by_a_host_of_minor_three() {
    assert_eq!(MIN_MINOR, 3);
    let mut world = World::new(Manners::LIKE_SPOTIFY, Manners::LIKE_TIDAL);
    world.join();
    let mut hello = world
        .sent_up
        .iter()
        .find_map(|message| match message {
            GuestMessage::Hello(hello) => Some(hello.clone()),
            _ => None,
        })
        .expect("the guest said hello");
    hello.minor = 2;
    let (door, _) = world.host.knock(world.now, [7; 32], &hello);
    assert_eq!(door, Door::Refuse(RefuseReason::Version));
}

/// Orca 2.1 speaks minor 4 and still lets a 2.0 guest (minor 3) in: the two agree on 3, which
/// leaves reactions and notes out between them.
#[test]
fn a_guest_of_minor_three_comes_in_to_a_host_of_minor_four() {
    const { assert!(MINOR >= 4) };
    let mut world = World::new(Manners::LIKE_SPOTIFY, Manners::LIKE_TIDAL);
    world.join();
    let mut hello = world
        .sent_up
        .iter()
        .find_map(|message| match message {
            GuestMessage::Hello(hello) => Some(hello.clone()),
            _ => None,
        })
        .expect("the guest said hello");
    hello.minor = 3;
    let (door, _) = world.host.knock(world.now, [8; 32], &hello);
    assert_ne!(door, Door::Refuse(RefuseReason::Version));
}
