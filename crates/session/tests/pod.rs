// <wtl> project: orca | file: crates/session/tests/pod.rs | author: watchthelight </wtl>
//! Who gets into a Pod, and what a guest can do to it once inside.

mod support;

use orca_protocol::{
    Action, Admit, GuestMessage, HostMessage, ItemId, NewItem, Outcome, Permissions, Place, Proof,
    RefuseReason, RejectReason,
};
use orca_session::{ANSWER_MS, Door, Finish, HostEffect, HostOutput, Proven, Stage};
use support::{
    Manners,
    world::{World, track},
};

const A: ItemId = ItemId::from_u128(0xA1);
const B: ItemId = ItemId::from_u128(0xB2);
const C: ItemId = ItemId::from_u128(0xC3);
const D: ItemId = ItemId::from_u128(0xD4);
const LONG: u32 = 200_000;

fn new() -> World {
    World::new(Manners::LIKE_SPOTIFY, Manners::LIKE_TIDAL)
}

/// A Pod with the guest in it and three tracks, the first of them playing.
fn pod() -> World {
    let mut world = new();
    world.join();
    world.add(&[(A, LONG), (B, LONG), (C, LONG)]);
    world.run(4_000);
    world
}

/// Both sides hold the same queue.
fn same_queue(world: &World) -> bool {
    let guest = world.guest.session().queue().expect("the guest has the queue");
    let host = world.host.session().queue();
    host.snapshot() == guest.snapshot() && host.check() == guest.check()
}

fn upcoming(world: &World) -> Vec<ItemId> {
    world.host.session().queue().upcoming().map(|item| item.id).collect()
}

#[test]
fn a_link_lets_the_guest_in_and_a_code_waits_for_the_host() {
    let mut world = new();
    world.add(&[(A, LONG), (B, LONG)]);
    world.run(3_000);
    world.join();
    assert_eq!(world.guest.session().stage(), Stage::Joined);
    assert!(world.host.session().guest_here());
    // The guest came into a Pod that was already playing and has all of it.
    assert!(same_queue(&world));
    assert_eq!(world.guest.session().timeline(), Some(world.timeline()));

    let mut world = new();
    world.proven = Proven::Code;
    world.dial(Some(Proof([3; 32])));
    world.run(500);
    assert_eq!(world.guest.session().stage(), Stage::Waiting);
    assert!(world.host.session().asking().is_some());
    assert!(world.host.session().guest().is_none());
    world.answer(true);
    world.run(500);
    assert_eq!(world.guest.session().stage(), Stage::Joined);
}

#[test]
fn the_host_can_say_no_or_nothing_and_a_proof_that_opens_nothing_is_refused() {
    let refused = |world: &World| match world.guest.session().over() {
        Some(Finish::Refused(reason)) => Some(reason),
        _ => None,
    };

    let mut world = new();
    world.proven = Proven::Code;
    world.dial(Some(Proof([3; 32])));
    world.run(500);
    world.answer(false);
    world.run(500);
    assert_eq!(refused(&world), Some(RefuseReason::Declined));
    assert!(world.host.session().guest().is_none());

    let mut world = new();
    world.proven = Proven::Code;
    world.dial(Some(Proof([3; 32])));
    world.run(u64::from(ANSWER_MS) + 2_000);
    assert_eq!(refused(&world), Some(RefuseReason::NoAnswer));
    assert!(world.host.session().asking().is_none());

    let mut world = new();
    world.proven = Proven::Invalid;
    world.dial(Some(Proof([3; 32])));
    world.run(500);
    assert_eq!(refused(&world), Some(RefuseReason::Invitation));
    assert!(world.host.session().guest().is_none());
}

#[test]
fn a_third_person_does_not_get_in_and_cannot_take_the_seat() {
    let mut world = pod();
    let hello = world
        .sent_up
        .iter()
        .find_map(|message| match message {
            GuestMessage::Hello(hello) => Some(hello.clone()),
            _ => None,
        })
        .expect("the guest said hello");
    let stranger = [9; 32];
    // With an invitation that is still good.
    let (door, effects) = world.host.knock(world.now, stranger, &hello);
    assert_eq!((door, effects.len()), (Door::Refuse(RefuseReason::Full), 0));
    // And claiming to be the guest who is coming back.
    let mut claim = hello.clone();
    claim.admit = Admit::Seat;
    let (door, effects) = world.host.knock(world.now, stranger, &claim);
    assert_eq!((door, effects.len()), (Door::Refuse(RefuseReason::Expired), 0));
    // The same while the guest is away, which is when the seat stands empty.
    world.redial_ms = None;
    world.cut();
    let (door, _) = world.host.knock(world.now, stranger, &claim);
    assert_eq!(door, Door::Refuse(RefuseReason::Expired));
    let (door, _) = world.host.knock(world.now, stranger, &hello);
    assert_eq!(door, Door::Refuse(RefuseReason::Full));
    assert!(world.host.session().guest().is_some());
}

#[test]
fn the_guest_edits_the_queue_and_both_hold_the_same() {
    let mut world = pod();
    let items = vec![NewItem { id: D, track: track("Another", LONG) }];
    let added = world.guest_act(Action::Add { items, place: Place::Next });
    let moved = world.guest_act(Action::Move { item: C, place: Place::Before { item: D } });
    let removed = world.guest_act(Action::Remove { item: B });
    // Before the host has answered, the guest already sees what it asked for.
    let view = world.guest.session().view(world.guest_now()).expect("joined");
    assert_eq!(view.upcoming().map(|item| item.id).collect::<Vec<_>>(), [C, D]);
    world.run(500);
    assert_eq!(upcoming(&world), [C, D]);
    assert!(same_queue(&world));
    let answers: Vec<_> = world.answers.iter().map(|(op, outcome, _)| (*op, *outcome)).collect();
    assert_eq!(
        answers,
        [(added, Outcome::Applied), (moved, Outcome::Applied), (removed, Outcome::Applied)]
    );
    assert_eq!(world.guest.session().waiting_intents(), 0);
}

#[test]
fn the_same_intent_twice_is_carried_out_once() {
    let mut world = pod();
    world.sent_up.clear();
    world.guest_act(Action::Remove { item: B });
    world.run(500);
    let intent = world
        .sent_up
        .iter()
        .find_map(|message| match message {
            GuestMessage::Intent(intent) => Some(intent.clone()),
            _ => None,
        })
        .expect("the intent went out");
    let before = (world.host.session().queue().rev(), world.host.session().seq());
    let effects = world.host.receive(world.now, GuestMessage::Intent(intent.clone()));
    let acks: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            HostEffect::Session(HostOutput::Send(HostMessage::Ack(ack))) => Some(*ack),
            _ => None,
        })
        .collect();
    assert_eq!(effects.len(), 1, "{effects:?}");
    assert_eq!((acks[0].op, acks[0].outcome), (intent.op, Outcome::Applied));
    assert_eq!((world.host.session().queue().rev(), world.host.session().seq()), before);
    assert_eq!(upcoming(&world), [C]);
}

#[test]
fn a_guest_without_the_right_is_told_no() {
    let mut world = pod();
    let permissions = Permissions { queue: false, playback: true };
    let effects = world.host.set_permissions(world.now, permissions);
    world.host_effects(effects);
    world.run(200);
    assert_eq!(world.guest.session().permissions(), Some(permissions));
    let add = world.guest_act(Action::Add {
        items: vec![NewItem { id: D, track: track("Another", LONG) }],
        place: Place::End,
    });
    let pause = world.guest_act(Action::Pause);
    world.run(500);
    assert_eq!(
        world.answers,
        [(add, Outcome::Rejected, Some(RejectReason::NotAllowed)), (pause, Outcome::Applied, None)]
    );
    assert_eq!(upcoming(&world), [B, C]);
    // What the guest showed for a moment is gone again.
    assert!(same_queue(&world));
    let view = world.guest.session().view(world.guest_now()).expect("joined");
    assert_eq!(view.upcoming().count(), 2);
}

#[test]
fn a_missed_event_is_made_up_from_a_snapshot() {
    let mut world = pod();
    world.lose_events = 1;
    assert_eq!(world.host_act(Action::Remove { item: B }), Ok(Outcome::Applied));
    world.run(300);
    // Nothing tells the guest yet that something is missing.
    assert!(!same_queue(&world));
    assert_eq!(world.host_act(Action::Remove { item: C }), Ok(Outcome::Applied));
    world.run(500);
    assert_eq!(world.guest.session().resyncs(), 1);
    assert!(same_queue(&world));
    assert_eq!(world.guest.session().seq(), world.host.session().seq());
}
