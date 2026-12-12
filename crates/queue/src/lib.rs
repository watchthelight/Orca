// <wtl> project: orca | file: crates/queue/src/lib.rs | author: watchthelight </wtl>
//! The Pod queue: one line of items with a mark, edited by the host and followed by the guest.
//!
//! The line is `history`, then the `current` item, then `upcoming`. Playing on moves the mark and
//! never reorders anything. The rules are written out in `docs/architecture/queue.md`.
//!
//! There is one way to change a queue: [`Queue::apply`], which takes an event. The guest feeds it
//! the events the host sends. The host's editing methods ([`Queue::add`], [`Queue::move_item`] and
//! the others) decide what an action means against the queue as it stands, turn it into events,
//! and put those through the same `apply`. So both sides run the same code on the same events,
//! and the host hands the events it gets back to the guest unchanged.
//!
//! Nothing here reads a clock or makes a random number. The caller passes both in.

mod apply;
mod edit;

use orca_protocol::{
    Check, ItemId, QueueItem, QueueSnapshot, RepeatMode, validate::MAX_QUEUE_ITEMS,
};

pub use apply::ApplyError;
pub use edit::{Change, Edit};

/// The most items the line holds: history, current and upcoming together.
pub const CAPACITY: usize = MAX_QUEUE_ITEMS;

/// One entry and the queue revision at which it came in. `clear` needs the revision: it removes
/// what the sender could see, and nothing that was added after.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    item: QueueItem,
    since: u64,
}

/// Where in the line an item sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    /// Already played. The number counts from the oldest.
    History(usize),
    /// The item at the mark.
    Current,
    /// Still to come. The number counts from the next one.
    Upcoming(usize),
}

/// The Pod queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queue {
    history: Vec<Entry>,
    current: Option<Entry>,
    upcoming: Vec<Entry>,
    repeat: RepeatMode,
    rev: u64,
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

impl Queue {
    /// An empty queue at revision zero, as a new Pod has it.
    pub const fn new() -> Self {
        Self {
            history: Vec::new(),
            current: None,
            upcoming: Vec::new(),
            repeat: RepeatMode::Off,
            rev: 0,
        }
    }

    /// The queue a snapshot describes. `None` when the snapshot is not a queue: an id twice, or
    /// more items than the line holds.
    pub fn from_snapshot(snapshot: &QueueSnapshot) -> Option<Self> {
        if snapshot.len() > CAPACITY {
            return None;
        }
        let entry = |item: &QueueItem| Entry { item: item.clone(), since: snapshot.rev };
        let queue = Self {
            history: snapshot.history.iter().map(entry).collect(),
            current: snapshot.current.as_ref().map(entry),
            upcoming: snapshot.upcoming.iter().map(entry).collect(),
            repeat: snapshot.repeat,
            rev: snapshot.rev,
        };
        let mut seen = std::collections::HashSet::with_capacity(queue.len());
        let distinct = queue.line().all(|item| seen.insert(item.id));
        distinct.then_some(queue)
    }

    /// The queue as it goes into a snapshot.
    pub fn snapshot(&self) -> QueueSnapshot {
        QueueSnapshot {
            rev: self.rev,
            repeat: self.repeat,
            history: self.history().cloned().collect(),
            current: self.current().cloned(),
            upcoming: self.upcoming().cloned().collect(),
        }
    }

    /// How many edits the queue has seen.
    pub const fn rev(&self) -> u64 {
        self.rev
    }

    /// The repeat mode.
    pub const fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    /// Items already played, oldest first.
    pub fn history(&self) -> impl DoubleEndedIterator<Item = &QueueItem> + ExactSizeIterator {
        self.history.iter().map(|entry| &entry.item)
    }

    /// The item at the mark.
    pub fn current(&self) -> Option<&QueueItem> {
        self.current.as_ref().map(|entry| &entry.item)
    }

    /// Items still to come, next first.
    pub fn upcoming(&self) -> impl DoubleEndedIterator<Item = &QueueItem> + ExactSizeIterator {
        self.upcoming.iter().map(|entry| &entry.item)
    }

    /// The whole line in order.
    pub fn line(&self) -> impl Iterator<Item = &QueueItem> {
        self.history().chain(self.current()).chain(self.upcoming())
    }

    /// The number of items in the line.
    pub fn len(&self) -> usize {
        self.history.len() + usize::from(self.current.is_some()) + self.upcoming.len()
    }

    /// True when the line holds nothing.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The hash both sides compare after every event.
    pub fn check(&self) -> Check {
        Check::of(
            self.history().map(|item| &item.id),
            self.current().map(|item| &item.id),
            self.upcoming().map(|item| &item.id),
            self.repeat,
        )
    }

    /// Where an item sits, if it is in the line.
    pub fn position(&self, id: ItemId) -> Option<Position> {
        if self.current().is_some_and(|item| item.id == id) {
            return Some(Position::Current);
        }
        if let Some(index) = self.upcoming_index(id) {
            return Some(Position::Upcoming(index));
        }
        self.history.iter().position(|entry| entry.item.id == id).map(Position::History)
    }

    /// An item of the line by its id.
    pub fn item(&self, id: ItemId) -> Option<&QueueItem> {
        self.line().find(|item| item.id == id)
    }

    /// The first upcoming item.
    pub fn next(&self) -> Option<&QueueItem> {
        self.upcoming().next()
    }

    /// The item played before the current one.
    pub fn previous(&self) -> Option<&QueueItem> {
        self.history().next_back()
    }

    /// The first item of the line: where a repeat of the whole queue starts again.
    pub fn first(&self) -> Option<&QueueItem> {
        self.line().next()
    }

    /// Playing time of the upcoming items in milliseconds.
    pub fn upcoming_ms(&self) -> u64 {
        self.upcoming().map(|item| u64::from(item.track.duration_ms)).sum()
    }

    fn upcoming_index(&self, id: ItemId) -> Option<usize> {
        self.upcoming.iter().position(|entry| entry.item.id == id)
    }

    fn contains(&self, id: ItemId) -> bool {
        self.position(id).is_some()
    }
}
