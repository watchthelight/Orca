// <wtl> project: orca | file: crates/session/tests/audit_2_0.rs | author: watchthelight </wtl>
//! Reproductions for docs/design/audit-2.0.md: an Orca 1.9 guest speaks protocol minor 2 and a
//! host of minor 3 must refuse it with `version`, as the shipped test does for minor 1.
//! Simulation only: no 1.9 program ran.

mod support;

use orca_protocol::{GuestMessage, MINOR, RefuseReason};
use orca_session::Door;
use support::{Manners, world::World};

#[test]
fn a_guest_of_minor_two_is_refused_by_a_host_of_minor_three() {
    assert_eq!(MINOR, 3);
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
