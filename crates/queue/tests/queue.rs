// <wtl> project: orca | file: crates/queue/tests/queue.rs | author: watchthelight </wtl>
//! The queue rules of docs/architecture/queue.md, and the promise that a guest who replays the
//! host's events ends up with the host's queue.

use orca_protocol::{
    Availability, AvailabilityState, Event, ItemId, NewItem, ParticipantId, Place, PlayState,
    RejectReason, RepeatMode, Timeline, Track, TransitionReason,
};
use orca_queue::{ApplyError, CAPACITY, Change, Edit, Position, Queue};
use proptest::prelude::*;

const HOST: ParticipantId = ParticipantId::HOST;
const GUEST: ParticipantId = ParticipantId::GUEST;

fn id(number: u128) -> ItemId {
    ItemId::from_u128(number)
}

fn new(number: u128) -> NewItem {
    NewItem {
        id: id(number),
        track: Track {
            artwork: None,
            isrc: None,
            title: format!("Track {number}"),
            artists: vec!["Artist".to_owned()],
            album: None,
            version: None,
            duration_ms: 180_000,
            explicit: None,
            year: None,
            refs: Vec::new(),
        },
        note: None,
    }
}

fn to(item: Option<ItemId>) -> Event {
    let state = if item.is_some() { PlayState::Preparing } else { PlayState::Idle };
    Event::Transition {
        timeline: Timeline { generation: 1, item, state, position_ms: 0, at: 0 },
        reason: TransitionReason::Start,
    }
}

fn upcoming(queue: &Queue) -> Vec<u128> {
    queue.upcoming().map(|item| item.id.0.as_u128()).collect()
}

fn history(queue: &Queue) -> Vec<u128> {
    queue.history().map(|item| item.id.0.as_u128()).collect()
}

fn current(queue: &Queue) -> Option<u128> {
    queue.current().map(|item| item.id.0.as_u128())
}

/// A queue with the items 1 to `count` upcoming.
fn filled(count: u128) -> Queue {
    let mut queue = Queue::new();
    queue.add((1..=count).map(new).collect(), &Place::End, HOST, 0).expect("room for the items");
    queue
}

#[test]
fn items_enter_together_and_in_order_at_the_named_place() {
    let mut queue = filled(3);
    queue.add(vec![new(10), new(11)], &Place::Next, GUEST, 5).expect("add at the front");
    assert_eq!(upcoming(&queue), [10, 11, 1, 2, 3]);
    queue.add(vec![new(20)], &Place::After { item: id(1) }, HOST, 5).expect("add after an item");
    queue.add(vec![new(21)], &Place::Before { item: id(1) }, HOST, 5).expect("add before an item");
    assert_eq!(upcoming(&queue), [10, 11, 21, 1, 20, 2, 3]);
    let added = queue.item(id(10)).expect("the item is in the line");
    assert_eq!((added.added_by, added.added_unix_ms), (GUEST, 5));
    assert_eq!(added.availability.get(ParticipantId::GUEST).state, AvailabilityState::Pending);
}

#[test]
fn after_the_current_item_means_first() {
    let mut queue = filled(3);
    queue.apply(&to(Some(id(1)))).expect("the first item starts");
    queue
        .add(vec![new(9)], &Place::After { item: id(1) }, HOST, 0)
        .expect("add after the current item");
    assert_eq!((current(&queue), upcoming(&queue)), (Some(1), vec![9, 2, 3]));
    assert_eq!(
        queue.add(vec![new(8)], &Place::Before { item: id(1) }, HOST, 0),
        Err(RejectReason::AnchorGone)
    );
}

#[test]
fn a_drag_lands_after_its_first_neighbor_or_before_its_second() {
    let mut queue = filled(5);
    let between = |after, before| Place::Between { after: id(after), before: id(before) };
    queue.move_item(id(5), &between(1, 2)).expect("both neighbors are there");
    assert_eq!(upcoming(&queue), [1, 5, 2, 3, 4]);
    queue.remove(id(1)).expect("remove the first neighbor");
    queue.move_item(id(4), &between(1, 5)).expect("the second neighbor is there");
    assert_eq!(upcoming(&queue), [4, 5, 2, 3]);
    queue.remove(id(5)).expect("remove the second neighbor");
    assert_eq!(queue.move_item(id(3), &between(1, 5)), Err(RejectReason::AnchorGone));
}

#[test]
fn a_move_that_changes_nothing_is_a_noop_and_a_removed_item_cannot_move() {
    let mut queue = filled(3);
    let rev = queue.rev();
    assert_eq!(queue.move_item(id(1), &Place::Next), Ok(Edit::Noop));
    assert_eq!(queue.move_item(id(3), &Place::End), Ok(Edit::Noop));
    assert_eq!(queue.move_item(id(2), &Place::After { item: id(1) }), Ok(Edit::Noop));
    assert_eq!(queue.move_item(id(2), &Place::Before { item: id(3) }), Ok(Edit::Noop));
    assert_eq!(queue.rev(), rev);
    assert_eq!(queue.move_item(id(2), &Place::After { item: id(2) }), Err(RejectReason::Invalid));
    queue.remove(id(2)).expect("remove");
    assert_eq!(queue.move_item(id(2), &Place::Next), Err(RejectReason::Gone));
    assert_eq!(queue.remove(id(2)), Ok(Edit::Noop));
}

#[test]
fn the_item_at_the_mark_and_played_items_cannot_be_removed() {
    let mut queue = filled(3);
    queue.apply(&to(Some(id(2)))).expect("the second item starts");
    assert_eq!((history(&queue), current(&queue), upcoming(&queue)), (vec![1], Some(2), vec![3]));
    assert_eq!(queue.remove(id(2)), Err(RejectReason::Gone));
    assert_eq!(queue.remove(id(1)), Err(RejectReason::Gone));
    assert_eq!(queue.apply(&Event::Removed { items: vec![id(2)] }), Err(ApplyError::Current));
}

#[test]
fn clear_takes_only_what_the_sender_could_see() {
    let mut queue = filled(3);
    let seen = queue.rev();
    queue.add(vec![new(9)], &Place::Next, GUEST, 0).expect("the other side adds meanwhile");
    queue.clear(seen).expect("clear");
    assert_eq!(upcoming(&queue), [9]);
    assert_eq!(queue.clear(seen), Ok(Edit::Noop));
    queue.clear(queue.rev()).expect("clear what is there now");
    assert!(upcoming(&queue).is_empty());
}

#[test]
fn shuffle_always_gives_another_order_of_the_same_items() {
    let mut queue = filled(6);
    queue.shuffle(&mut |below| below - 1).expect("a pick that would change nothing");
    assert_ne!(upcoming(&queue), [1, 2, 3, 4, 5, 6]);
    let mut sorted = upcoming(&queue);
    sorted.sort_unstable();
    assert_eq!(sorted, [1, 2, 3, 4, 5, 6]);
    assert_eq!(filled(1).shuffle(&mut |_| 0), Ok(Edit::Noop));
}

/// A queue whose items 1 to `count` are upcoming, each added by the person `by` names.
fn added_by(by: &[ParticipantId]) -> Queue {
    let mut queue = Queue::new();
    for (at, who) in by.iter().enumerate() {
        queue.add(vec![new(at as u128 + 1)], &Place::End, *who, 0).expect("room");
    }
    queue
}

#[test]
fn balance_gives_turns_in_one_reordered_event_and_the_guest_ends_the_same() {
    let mut host = added_by(&[HOST, HOST, HOST, GUEST, GUEST]);
    let mut guest = host.clone();
    let changes = host.balance().expect("balance").into_changes();
    assert_eq!(upcoming(&host), [1, 4, 2, 5, 3]);
    assert_eq!(changes.len(), 1);
    assert!(matches!(changes[0].event, Event::Reordered { .. }));
    guest.apply(&changes[0].event).expect("the guest applies it");
    assert_eq!(guest.check(), host.check());
    assert_eq!(upcoming(&guest), upcoming(&host));
}

#[test]
fn balance_leaves_the_current_item_and_the_history_where_they_are() {
    let mut queue = added_by(&[HOST, GUEST, HOST, HOST, GUEST]);
    queue.apply(&to(Some(id(2)))).expect("the mark moves");
    let (before, now) = (history(&queue), current(&queue));
    queue.balance().expect("balance");
    // Upcoming were 3 (host), 4 (host), 5 (guest).
    assert_eq!(upcoming(&queue), [3, 5, 4]);
    assert_eq!((history(&queue), current(&queue)), (before, now));
}

#[test]
fn balance_of_a_balanced_or_single_person_queue_is_a_noop_that_costs_no_revision() {
    for by in [vec![HOST, GUEST, HOST, GUEST], vec![HOST, HOST, HOST], vec![HOST], vec![]] {
        let mut queue = added_by(&by);
        let rev = queue.rev();
        assert_eq!(queue.balance(), Ok(Edit::Noop));
        assert_eq!(queue.rev(), rev);
    }
    // Once balanced, balancing again does nothing.
    let mut queue = added_by(&[HOST, HOST, GUEST]);
    queue.balance().expect("balance");
    assert_eq!(queue.balance(), Ok(Edit::Noop));
}

#[test]
fn a_full_line_drops_its_oldest_history_and_then_refuses() {
    let mut queue = Queue::new();
    for batch in 0..10 {
        let items = (0..50).map(|n| new(batch * 50 + n + 1)).collect();
        queue.add(items, &Place::End, HOST, 0).expect("room for 500");
    }
    assert_eq!(queue.len(), CAPACITY);
    assert_eq!(queue.add(vec![new(900)], &Place::End, HOST, 0), Err(RejectReason::Full));

    queue.apply(&to(Some(id(3)))).expect("the third item starts");
    let edit =
        queue.add(vec![new(900), new(901)], &Place::End, HOST, 0).expect("history makes room");
    let changes = edit.into_changes();
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0].event, Event::Removed { items: vec![id(1), id(2)] });
    assert_eq!(changes[1].rev, changes[0].rev + 1);
    assert_eq!((changes[1].rev, changes[1].check), (queue.rev(), queue.check()));
    assert_eq!((queue.len(), history(&queue)), (CAPACITY, vec![]));
    assert_eq!(queue.add(vec![new(902)], &Place::End, HOST, 0), Err(RejectReason::Full));
}

#[test]
fn the_mark_moves_and_nothing_else_does() {
    let mut queue = filled(4);
    queue.apply(&to(Some(id(1)))).expect("start");
    queue.apply(&to(Some(id(2)))).expect("next");
    assert_eq!(queue.previous().map(|item| item.id), Some(id(1)));
    queue.apply(&to(Some(id(1)))).expect("back to the one before");
    assert_eq!(
        (history(&queue), current(&queue), upcoming(&queue)),
        (vec![], Some(1), vec![2, 3, 4])
    );
    queue.apply(&to(None)).expect("past the last item");
    assert_eq!(
        (history(&queue), current(&queue), upcoming(&queue)),
        (vec![1, 2, 3, 4], None, vec![])
    );
    assert_eq!(queue.position(id(4)), Some(Position::History(3)));
    assert_eq!(queue.apply(&to(Some(id(77)))), Err(ApplyError::Missing));
}

#[test]
fn the_successor_follows_the_repeat_mode() {
    let mut queue = filled(2);
    queue.apply(&to(Some(id(1)))).expect("start");
    assert_eq!(queue.successor(), Some(id(2)));
    queue.apply(&to(Some(id(2)))).expect("next");
    assert_eq!(queue.successor(), None);
    queue.set_repeat(RepeatMode::Queue).expect("repeat the queue");
    assert_eq!(queue.successor(), Some(id(1)));
    assert_eq!(queue.set_repeat(RepeatMode::Queue), Ok(Edit::Noop));
}

#[test]
fn availability_is_kept_per_side_and_does_not_count_as_an_edit() {
    let mut queue = filled(2);
    let rev = queue.rev();
    let found = Availability { state: AvailabilityState::Alternative, confidence: Some(71) };
    queue.set_availability(id(2), GUEST, found).expect("record");
    assert_eq!(
        queue.item(id(2)).map(|item| *item.availability.get(ParticipantId::GUEST)),
        Some(found)
    );
    assert_eq!(
        queue.item(id(2)).map(|item| *item.availability.get(ParticipantId::HOST)),
        Some(Availability::PENDING)
    );
    assert_eq!(queue.rev(), rev);
    assert_eq!(queue.set_availability(id(2), GUEST, found), Ok(Edit::Noop));
    assert_eq!(queue.set_availability(id(9), GUEST, found), Err(RejectReason::Gone));
    let unsure = Availability { state: AvailabilityState::Matched, confidence: None };
    assert_eq!(queue.set_availability(id(2), GUEST, unsure), Err(RejectReason::Invalid));
}

#[test]
fn a_snapshot_gives_the_same_queue_back() {
    let mut queue = filled(5);
    queue.apply(&to(Some(id(2)))).expect("start at the second");
    queue.set_repeat(RepeatMode::Track).expect("repeat");
    let copy = Queue::from_snapshot(&queue.snapshot()).expect("a queue's own snapshot is a queue");
    assert_eq!(
        (copy.check(), copy.rev(), copy.snapshot()),
        (queue.check(), queue.rev(), queue.snapshot())
    );

    let mut twice = queue.snapshot();
    twice.upcoming.push(twice.upcoming[0].clone());
    assert!(Queue::from_snapshot(&twice).is_none());
}

#[test]
fn an_event_that_does_not_fit_leaves_the_queue_alone() {
    let mut queue = filled(3);
    let before = queue.clone();
    let stranger = Event::Moved { item: id(2), after: Some(id(50)) };
    assert_eq!(queue.apply(&stranger), Err(ApplyError::Missing));
    assert_eq!(
        queue.apply(&Event::Reordered { order: vec![id(1), id(2)] }),
        Err(ApplyError::Order)
    );
    assert_eq!(
        queue.apply(&Event::Reordered { order: vec![id(1), id(2), id(2)] }),
        Err(ApplyError::Order)
    );
    let again = filled(1).snapshot().upcoming;
    assert_eq!(
        queue.apply(&Event::Added { items: again, after: None }),
        Err(ApplyError::Duplicate)
    );
    assert_eq!(queue, before);
}

/// One thing a participant or the host's engine can do to the queue. Items are named by a small
/// number, so that actions often meet items that exist and often ones that do not.
#[derive(Clone, Debug)]
enum Step {
    Add(Vec<u8>, Spot),
    Move(u8, Spot),
    Remove(u8),
    Clear(u8),
    Shuffle(u8),
    Balance,
    Repeat(u8),
    Available(u8, bool),
    Advance,
    Back,
    Jump(u8),
}

#[derive(Clone, Debug)]
enum Spot {
    Next,
    End,
    After(u8),
    Before(u8),
    Between(u8, u8),
}

fn spot() -> impl Strategy<Value = Spot> {
    prop_oneof![
        Just(Spot::Next),
        Just(Spot::End),
        (0..24u8).prop_map(Spot::After),
        (0..24u8).prop_map(Spot::Before),
        (0..24u8, 0..24u8).prop_map(|(after, before)| Spot::Between(after, before)),
    ]
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => (prop::collection::vec(0..24u8, 1..4), spot()).prop_map(|(items, spot)| Step::Add(items, spot)),
        3 => (0..24u8, spot()).prop_map(|(item, spot)| Step::Move(item, spot)),
        2 => (0..24u8).prop_map(Step::Remove),
        1 => (0..4u8).prop_map(Step::Clear),
        1 => (0..8u8).prop_map(Step::Shuffle),
        1 => Just(Step::Balance),
        1 => (0..3u8).prop_map(Step::Repeat),
        1 => (0..24u8, any::<bool>()).prop_map(|(item, found)| Step::Available(item, found)),
        3 => Just(Step::Advance),
        1 => Just(Step::Back),
        1 => (0..24u8).prop_map(Step::Jump),
    ]
}

fn place(spot: &Spot) -> Place {
    let item = |number: u8| id(u128::from(number));
    match spot {
        Spot::Next => Place::Next,
        Spot::End => Place::End,
        Spot::After(a) => Place::After { item: item(*a) },
        Spot::Before(b) => Place::Before { item: item(*b) },
        Spot::Between(a, b) => Place::Between { after: item(*a), before: item(*b) },
    }
}

/// Do one step on the host's queue and give back what it changed.
fn run(host: &mut Queue, step: &Step) -> Vec<Change> {
    let item = |number: u8| id(u128::from(number));
    let edit = match step {
        Step::Add(items, spot) => {
            // Two people add, so that a balance has something to do.
            let by = if items[0] % 2 == 0 { HOST } else { GUEST };
            host.add(items.iter().map(|n| new(u128::from(*n))).collect(), &place(spot), by, 1)
        }
        Step::Balance => host.balance(),
        Step::Move(n, spot) => host.move_item(item(*n), &place(spot)),
        Step::Remove(n) => host.remove(item(*n)),
        Step::Clear(behind) => host.clear(host.rev().saturating_sub(u64::from(*behind))),
        Step::Shuffle(seed) => {
            let mut state = usize::from(*seed);
            host.shuffle(&mut |below| {
                state = state.wrapping_mul(31).wrapping_add(7);
                state % below
            })
        }
        Step::Repeat(mode) => host.set_repeat(
            [RepeatMode::Off, RepeatMode::Track, RepeatMode::Queue][usize::from(*mode)],
        ),
        Step::Available(n, found) => {
            let state = if *found { Availability::CERTAIN } else { Availability::PENDING };
            host.set_availability(item(*n), GUEST, state)
        }
        Step::Advance => return transition(host, host.successor()),
        Step::Back => return transition(host, host.previous().map(|item| item.id)),
        Step::Jump(n) => {
            let Ok(edit) = host.move_item(item(*n), &Place::Next) else {
                return Vec::new();
            };
            let mut changes = edit.into_changes();
            changes.extend(transition(host, Some(item(*n))));
            return changes;
        }
    };
    edit.map(Edit::into_changes).unwrap_or_default()
}

fn transition(host: &mut Queue, target: Option<ItemId>) -> Vec<Change> {
    let event = to(target);
    host.apply(&event).expect("the host moves the mark onto an item of its own line");
    vec![Change { event, rev: host.rev(), check: host.check() }]
}

proptest! {
    /// Whatever happens on the host, a guest that replays the events has the same queue after
    /// every one of them, and the queue stays a line of distinct items within its capacity.
    #[test]
    fn a_guest_that_replays_the_events_has_the_hosts_queue(steps in prop::collection::vec(step(), 1..80)) {
        let mut host = Queue::new();
        let mut guest = Queue::new();
        for step in &steps {
            let before = host.clone();
            let changes = run(&mut host, step);
            if changes.is_empty() {
                prop_assert_eq!(&host, &before, "a refused or empty step changed the queue: {:?}", step);
            }
            for change in &changes {
                prop_assert_eq!(guest.apply(&change.event), Ok(true));
                prop_assert_eq!((guest.rev(), guest.check()), (change.rev, change.check));
            }
            prop_assert_eq!(guest.snapshot(), host.snapshot());

            let mut ids: Vec<ItemId> = host.line().map(|item| item.id).collect();
            let count = ids.len();
            ids.sort_unstable();
            ids.dedup();
            prop_assert_eq!(ids.len(), count);
            prop_assert!(count <= CAPACITY);
        }
        let rebuilt = Queue::from_snapshot(&host.snapshot()).expect("a queue's own snapshot is a queue");
        prop_assert_eq!(rebuilt.check(), guest.check());
    }
}
