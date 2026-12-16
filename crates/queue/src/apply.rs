// <wtl> project: orca | file: crates/queue/src/apply.rs | author: watchthelight </wtl>
//! The one way a queue changes: an event is applied to it.

use std::collections::HashSet;

use orca_protocol::{Event, ItemId, QueueItem, Reacted};

use crate::{CAPACITY, Entry, Queue};

/// An event that does not fit the queue it was applied to.
///
/// On the host this cannot happen, because the host builds its events from the queue they are
/// applied to. On the guest it means the two copies have drifted apart, and the answer is to ask
/// for a snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ApplyError {
    /// The event names an item that is not where the event says it is.
    #[error("the event names an item that is not there")]
    Missing,
    /// The event brings an item whose id is already in the line.
    #[error("the event adds an item that is already in the line")]
    Duplicate,
    /// The line would hold more items than it may.
    #[error("the line would hold more than {CAPACITY} items")]
    Overflow,
    /// A new order that is not the upcoming items in another order.
    #[error("the new order does not hold exactly the upcoming items")]
    Order,
    /// The item at the mark cannot leave the queue. Only a transition moves the mark.
    #[error("the event removes the current item")]
    Current,
}

impl Queue {
    /// Apply one event.
    ///
    /// Returns whether the event was about the queue. Events about other things (a timeline
    /// change on the same item, a participant, permissions) leave the queue as it is and give
    /// `Ok(false)`. On an error the queue is unchanged.
    pub fn apply(&mut self, event: &Event) -> Result<bool, ApplyError> {
        match event {
            Event::Added { items, after } => self.added(items, *after)?,
            Event::Moved { item, after } => self.moved(*item, *after)?,
            Event::Removed { items } => self.removed(items)?,
            Event::Reordered { order } => self.reordered(order)?,
            Event::Repeat { mode } => {
                self.repeat = *mode;
                self.rev += 1;
            }
            Event::Availability { item, who, availability } => {
                let entry = self.entry_mut(*item).ok_or(ApplyError::Missing)?;
                *entry.item.availability.get_mut(*who) = *availability;
            }
            Event::Reacted { item, who, reaction, on } => {
                let entry = self.entry_mut(*item).ok_or(ApplyError::Missing)?;
                let reactions = &mut entry.item.reactions;
                reactions.retain(|r| !(r.who == *who && r.reaction == *reaction));
                if *on {
                    reactions.push(Reacted { who: *who, reaction: *reaction });
                }
            }
            Event::Transition { timeline, .. } => self.mark(timeline.item)?,
            Event::Timeline { .. }
            | Event::Readiness { .. }
            | Event::Participant { .. }
            | Event::Permissions { .. }
            | Event::Chat { .. }
            | Event::Advert { .. }
            | Event::Asked { .. }
            | Event::Answered { .. }
            | Event::Offer { .. }
            | Event::Unknown => return Ok(false),
        }
        Ok(true)
    }

    fn added(&mut self, items: &[QueueItem], after: Option<ItemId>) -> Result<(), ApplyError> {
        let at = self.slot_after(after)?;
        let mut seen = HashSet::with_capacity(items.len());
        if items.iter().any(|item| self.contains(item.id) || !seen.insert(item.id)) {
            return Err(ApplyError::Duplicate);
        }
        if self.len() + items.len() > CAPACITY {
            return Err(ApplyError::Overflow);
        }
        self.rev += 1;
        let since = self.rev;
        self.upcoming.splice(at..at, items.iter().map(|item| Entry { item: item.clone(), since }));
        Ok(())
    }

    fn moved(&mut self, item: ItemId, after: Option<ItemId>) -> Result<(), ApplyError> {
        let from = self.upcoming_index(item).ok_or(ApplyError::Missing)?;
        if after == Some(item) {
            return Err(ApplyError::Missing);
        }
        // Look the neighbor up before anything moves, so that an error leaves the queue alone.
        let anchor = self.slot_after(after)?;
        let entry = self.upcoming.remove(from);
        let at = if anchor > from { anchor - 1 } else { anchor };
        self.upcoming.insert(at, entry);
        self.rev += 1;
        Ok(())
    }

    fn removed(&mut self, items: &[ItemId]) -> Result<(), ApplyError> {
        let gone: HashSet<ItemId> = items.iter().copied().collect();
        if self.current().is_some_and(|item| gone.contains(&item.id)) {
            return Err(ApplyError::Current);
        }
        if gone.len() != items.len() || !items.iter().all(|id| self.contains(*id)) {
            return Err(ApplyError::Missing);
        }
        self.history.retain(|entry| !gone.contains(&entry.item.id));
        self.upcoming.retain(|entry| !gone.contains(&entry.item.id));
        self.rev += 1;
        Ok(())
    }

    fn reordered(&mut self, order: &[ItemId]) -> Result<(), ApplyError> {
        let wanted: HashSet<ItemId> = order.iter().copied().collect();
        let same = order.len() == self.upcoming.len()
            && wanted.len() == order.len()
            && self.upcoming.iter().all(|entry| wanted.contains(&entry.item.id));
        if !same {
            return Err(ApplyError::Order);
        }
        let mut old: Vec<Option<Entry>> = self.upcoming.drain(..).map(Some).collect();
        for id in order {
            let found =
                old.iter_mut().find(|slot| slot.as_ref().is_some_and(|entry| entry.item.id == *id));
            if let Some(entry) = found.and_then(Option::take) {
                self.upcoming.push(entry);
            }
        }
        self.rev += 1;
        Ok(())
    }

    /// Move the mark onto an item of the line, or past the last item. Nothing changes its place:
    /// the line is only cut at another point.
    fn mark(&mut self, target: Option<ItemId>) -> Result<(), ApplyError> {
        let Some(target) = target else {
            self.history.extend(self.current.take());
            self.history.append(&mut self.upcoming);
            return Ok(());
        };
        if !self.contains(target) {
            return Err(ApplyError::Missing);
        }
        let mut line = std::mem::take(&mut self.history);
        line.extend(self.current.take());
        line.append(&mut self.upcoming);
        let at =
            line.iter().position(|entry| entry.item.id == target).ok_or(ApplyError::Missing)?;
        self.upcoming = line.split_off(at + 1);
        self.current = line.pop();
        self.history = line;
        Ok(())
    }

    /// The place in `upcoming` directly after the named upcoming item, or the front for `None`.
    fn slot_after(&self, after: Option<ItemId>) -> Result<usize, ApplyError> {
        match after {
            None => Ok(0),
            Some(id) => self.upcoming_index(id).map(|index| index + 1).ok_or(ApplyError::Missing),
        }
    }

    fn entry_mut(&mut self, id: ItemId) -> Option<&mut Entry> {
        self.history
            .iter_mut()
            .chain(self.current.as_mut())
            .chain(self.upcoming.iter_mut())
            .find(|entry| entry.item.id == id)
    }
}
