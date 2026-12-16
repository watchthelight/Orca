// <wtl> project: orca | file: crates/session/src/handover.rs | author: watchthelight </wtl>
//! Handing a Pod to a guest (minor 8, docs/decisions/0024-handing-the-pod-to-a-guest.md).
//!
//! The host offers the Pod to one guest. Nothing starts on that guest's computer until the
//! guest says yes. Then the guest's side becomes the host with the Pod as it already holds it,
//! the queue, the timeline, the people and the chat, and the host that handed over becomes a
//! guest. The host is always seat 0, so the two swap seats: the new host takes seat 0 and the
//! old one sits where the new host sat. Everybody else keeps their seat and connects to the
//! new host the way a guest comes back after a drop.
//!
//! What is here is what both conversions share: the Pod as one side hands it to its own next
//! role, and the swap of two seats in everything that names a seat.

use std::collections::BTreeMap;

use orca_protocol::{
    ParticipantId, PerPeer, Permissions, PictureBytes, PodId, Profile, Readiness, Timeline,
};
use orca_queue::Queue;

use crate::{Chat, host::Key};

/// How long a guest has to answer the host's offer of the Pod, in milliseconds.
pub const OFFER_MS: u32 = 60_000;

/// One person of the Pod, other than the side that holds the [`Estate`].
#[derive(Clone, Debug)]
pub(crate) struct Person {
    pub(crate) profile: Profile,
    pub(crate) picture: Option<PictureBytes>,
    /// The key this person's side connects with, where the host told it.
    pub(crate) key: Option<Key>,
    /// The minor protocol version agreed with this person.
    pub(crate) minor: u16,
}

/// A Pod as a side carries it from one role into the other. The seats are the ones after the
/// swap, and the timeline is in the clock the next role reads.
#[derive(Clone, Debug)]
pub(crate) struct Estate {
    pub(crate) pod: PodId,
    pub(crate) seq: u64,
    pub(crate) queue: Queue,
    pub(crate) timeline: Timeline,
    pub(crate) readiness: PerPeer<Readiness>,
    pub(crate) permissions: Permissions,
    pub(crate) chat: Chat,
    pub(crate) grace_ms: u32,
    /// Everyone but this side, by the seat they hold after the swap.
    pub(crate) people: BTreeMap<ParticipantId, Person>,
}

/// The seat `id` names once `a` and `b` have swapped.
pub(crate) fn swapped(id: ParticipantId, a: ParticipantId, b: ParticipantId) -> ParticipantId {
    if id == a {
        b
    } else if id == b {
        a
    } else {
        id
    }
}

/// The queue with `a` and `b` swapped in who added an item, who can play it and who reacted
/// to it. The revision stays: the items and their order are the same.
pub(crate) fn swap_queue(queue: &Queue, a: ParticipantId, b: ParticipantId) -> Option<Queue> {
    let mut snapshot = queue.snapshot();
    let items = snapshot
        .history
        .iter_mut()
        .chain(snapshot.current.iter_mut())
        .chain(&mut snapshot.upcoming);
    for item in items {
        item.added_by = swapped(item.added_by, a, b);
        item.availability = swap_seats(&item.availability, a, b);
        for reacted in &mut item.reactions {
            reacted.who = swapped(reacted.who, a, b);
        }
    }
    Queue::from_snapshot(&snapshot)
}

/// A value for every seat, with those of `a` and `b` swapped.
pub(crate) fn swap_seats<T: Clone>(
    per: &PerPeer<T>,
    a: ParticipantId,
    b: ParticipantId,
) -> PerPeer<T> {
    let mut out = per.clone();
    *out.get_mut(a) = per.get(b).clone();
    *out.get_mut(b) = per.get(a).clone();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_seats_swap_and_the_others_stay() {
        let (host, second, third) =
            (ParticipantId::HOST, ParticipantId::SECOND_GUEST, ParticipantId::GUEST);
        assert_eq!(swapped(host, host, second), second);
        assert_eq!(swapped(second, host, second), host);
        assert_eq!(swapped(third, host, second), third);
        let mut per = PerPeer::both(0u8);
        *per.get_mut(host) = 1;
        *per.get_mut(second) = 2;
        let after = swap_seats(&per, host, second);
        assert_eq!((*after.get(host), *after.get(second), *after.get(third)), (2, 1, 0));
    }
}
