// <wtl> project: orca | file: crates/queue/src/edit.rs | author: watchthelight </wtl>
//! The host's side: what an action means against the queue as it stands.
//!
//! Every method here either changes nothing and says why, or builds the events for the change,
//! applies them to this queue, and returns them for the guest.

use std::collections::HashSet;

use orca_protocol::{
    Availability, Check, Event, ItemId, NewItem, ParticipantId, PerPeer, Place, QueueItem,
    Reaction, RejectReason, RepeatMode, Validate, validate::MAX_ADD_ITEMS,
};

use crate::{CAPACITY, Queue};

/// One event of an edit, with the queue's revision and hash as they were right after it. An edit
/// can be more than one event, and the guest compares after each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// What the guest needs to make the same change.
    pub event: Event,
    /// The queue's revision after the event.
    pub rev: u64,
    /// The queue's hash after the event.
    pub check: Check,
}

/// What an accepted action did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// The queue changed, in these steps.
    Applied(Vec<Change>),
    /// There was nothing to do: the queue already is what the action asks for.
    Noop,
}

impl Edit {
    /// The steps of the edit. None for a no-op.
    pub fn into_changes(self) -> Vec<Change> {
        match self {
            Self::Applied(changes) => changes,
            Self::Noop => Vec::new(),
        }
    }
}

impl Queue {
    /// Put new items into `upcoming`, together and in order.
    ///
    /// When the line is full, the oldest history items make room and the guest is told so with
    /// a `removed` event ahead of the `added` one. With no history left the answer is `full`.
    pub fn add(
        &mut self,
        items: Vec<NewItem>,
        place: &Place,
        by: ParticipantId,
        now_unix_ms: u64,
    ) -> Result<Edit, RejectReason> {
        if items.is_empty() || items.len() > MAX_ADD_ITEMS {
            return Err(RejectReason::Invalid);
        }
        let mut seen = HashSet::with_capacity(items.len());
        if items.iter().any(|item| self.contains(item.id) || !seen.insert(item.id)) {
            return Err(RejectReason::Invalid);
        }
        let after = self.neighbor(place, None)?;

        let mut events = Vec::with_capacity(2);
        let excess = (self.len() + items.len()).saturating_sub(CAPACITY);
        if excess > self.history.len() {
            return Err(RejectReason::Full);
        }
        if excess > 0 {
            let oldest = self.history().take(excess).map(|item| item.id).collect();
            events.push(Event::Removed { items: oldest });
        }
        let items = items
            .into_iter()
            .map(|new| QueueItem {
                id: new.id,
                added_by: by,
                added_unix_ms: now_unix_ms,
                track: new.track,
                availability: PerPeer::both(Availability::PENDING),
                note: new.note,
                reactions: Vec::new(),
            })
            .collect();
        events.push(Event::Added { items, after });
        self.commit(events)
    }

    /// Move an upcoming item to another place in `upcoming`.
    pub fn move_item(&mut self, item: ItemId, place: &Place) -> Result<Edit, RejectReason> {
        let from = self.upcoming_index(item).ok_or(RejectReason::Gone)?;
        let after = self.neighbor(place, Some(item))?;
        let before_it =
            from.checked_sub(1).and_then(|index| self.upcoming().nth(index)).map(|other| other.id);
        if after == before_it {
            return Ok(Edit::Noop);
        }
        self.commit(vec![Event::Moved { item, after }])
    }

    /// Take an upcoming item out.
    ///
    /// An id that is nowhere in the line was removed before, so there is nothing to do. An item
    /// that has reached the mark or passed it is not in the queue to be removed any more.
    pub fn remove(&mut self, item: ItemId) -> Result<Edit, RejectReason> {
        if self.upcoming_index(item).is_some() {
            return self.commit(vec![Event::Removed { items: vec![item] }]);
        }
        if self.contains(item) { Err(RejectReason::Gone) } else { Ok(Edit::Noop) }
    }

    /// Take out the upcoming items that were there at revision `base_rev`. Items added after
    /// that were never on the sender's screen, and they stay.
    pub fn clear(&mut self, base_rev: u64) -> Result<Edit, RejectReason> {
        let seen: Vec<ItemId> = self
            .upcoming
            .iter()
            .filter(|entry| entry.since <= base_rev)
            .map(|entry| entry.item.id)
            .collect();
        if seen.is_empty() {
            return Ok(Edit::Noop);
        }
        self.commit(vec![Event::Removed { items: seen }])
    }

    /// Put the upcoming items into a new order.
    ///
    /// `pick(n)` must give a number below `n`, each with the same chance. The result is always
    /// another order than before, so the action is never without effect.
    pub fn shuffle(&mut self, pick: &mut dyn FnMut(usize) -> usize) -> Result<Edit, RejectReason> {
        let before: Vec<ItemId> = self.upcoming().map(|item| item.id).collect();
        if before.len() < 2 {
            return Ok(Edit::Noop);
        }
        let mut order = before.clone();
        for last in (1..order.len()).rev() {
            order.swap(last, pick(last + 1) % (last + 1));
        }
        if order == before {
            order.rotate_left(1);
        }
        self.commit(vec![Event::Reordered { order }])
    }

    /// Put the upcoming items in the order that gives each person who added one equal turns
    /// (`orca_balance::order`, docs/decisions/0028-queue-balance.md). The first upcoming item
    /// stays first, each person's items keep their own order, and a queue that already stands
    /// that way is left alone.
    pub fn balance(&mut self) -> Result<Edit, RejectReason> {
        let rows: Vec<(ItemId, ParticipantId)> =
            self.upcoming().map(|item| (item.id, item.added_by)).collect();
        let order = orca_balance::order(&rows);
        if order.iter().eq(rows.iter().map(|(id, _)| id)) {
            return Ok(Edit::Noop);
        }
        self.commit(vec![Event::Reordered { order }])
    }

    /// Set the repeat mode.
    pub fn set_repeat(&mut self, mode: RepeatMode) -> Result<Edit, RejectReason> {
        if self.repeat == mode {
            return Ok(Edit::Noop);
        }
        self.commit(vec![Event::Repeat { mode }])
    }

    /// Record what one side's provider can do with an item.
    pub fn set_availability(
        &mut self,
        item: ItemId,
        who: ParticipantId,
        availability: Availability,
    ) -> Result<Edit, RejectReason> {
        availability.validate().map_err(|_| RejectReason::Invalid)?;
        let known = self.item(item).ok_or(RejectReason::Gone)?;
        if *known.availability.get(who) == availability {
            return Ok(Edit::Noop);
        }
        self.commit(vec![Event::Availability { item, who, availability }])
    }

    /// Give or take back one of a person's reactions to an item. Reactions do not change the
    /// queue's order or revision.
    pub fn set_reaction(
        &mut self,
        item: ItemId,
        who: ParticipantId,
        reaction: Reaction,
        on: bool,
    ) -> Result<Edit, RejectReason> {
        let known = self.item(item).ok_or(RejectReason::Gone)?;
        let has = known.reactions.iter().any(|r| r.who == who && r.reaction == reaction);
        if has == on {
            return Ok(Edit::Noop);
        }
        self.commit(vec![Event::Reacted { item, who, reaction, on }])
    }

    /// Which item the mark goes to when the current one is over and the listener has not asked
    /// for anything else: the next upcoming item, or the first of the line when the queue
    /// repeats, or none. Repeating one track is the caller's business, since the mark stays.
    pub fn successor(&self) -> Option<ItemId> {
        let ahead = self.next().map(|item| item.id);
        match self.repeat {
            RepeatMode::Queue => ahead.or_else(|| self.first().map(|item| item.id)),
            RepeatMode::Off | RepeatMode::Track => ahead,
        }
    }

    /// The upcoming item that the new or moved item follows at `place`, or `None` for the front.
    /// `moving` is the item that is being moved, which is looked past as if it were not there.
    fn neighbor(
        &self,
        place: &Place,
        moving: Option<ItemId>,
    ) -> Result<Option<ItemId>, RejectReason> {
        let is_current = |id: ItemId| self.current().is_some_and(|item| item.id == id);
        let after = |id: ItemId| {
            if Some(id) == moving {
                Err(RejectReason::Invalid)
            } else if is_current(id) {
                Ok(None)
            } else if self.upcoming_index(id).is_some() {
                Ok(Some(id))
            } else {
                Err(RejectReason::AnchorGone)
            }
        };
        let before = |id: ItemId| {
            if Some(id) == moving {
                return Err(RejectReason::Invalid);
            }
            let index = self.upcoming_index(id).ok_or(RejectReason::AnchorGone)?;
            Ok(self
                .upcoming()
                .take(index)
                .rfind(|item| Some(item.id) != moving)
                .map(|item| item.id))
        };
        match place {
            Place::Next => Ok(None),
            Place::End => {
                Ok(self.upcoming().rfind(|item| Some(item.id) != moving).map(|item| item.id))
            }
            Place::After { item } => after(*item),
            Place::Before { item } => before(*item),
            Place::Between { after: first, before: second } => {
                if first == second {
                    return Err(RejectReason::Invalid);
                }
                match after(*first) {
                    Err(RejectReason::AnchorGone) => before(*second),
                    found => found,
                }
            }
            Place::Unknown => Err(RejectReason::Invalid),
        }
    }

    /// Apply events that were built from this queue. They fit by construction. If one does not,
    /// the queue is put back as it was and the action is refused, so the guest never hears of a
    /// change the host did not make.
    fn commit(&mut self, events: Vec<Event>) -> Result<Edit, RejectReason> {
        let before = self.clone();
        let mut changes = Vec::with_capacity(events.len());
        for event in events {
            if self.apply(&event).is_err() {
                *self = before;
                return Err(RejectReason::Other);
            }
            changes.push(Change { event, rev: self.rev, check: self.check() });
        }
        Ok(Edit::Applied(changes))
    }
}
