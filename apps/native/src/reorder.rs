// <wtl> project: orca | file: apps/native/src/reorder.rs | author: watchthelight </wtl>
//! Moving a queue row by hand (`lib/queue.ts`, `pod/Queue.svelte`).
//!
//! The host's list is the one that counts. What this side asked for and the host has not
//! answered is kept apart as moves, and the list on screen is the host's with those moves
//! replayed on top. Everything goes by the id of an item, never by position: between a drop
//! here and the host's answer the others may have added, moved or removed rows.

use std::time::{Duration, Instant};

use orca_interface::field::Field;
use orca_interface::pod::Item;
use orca_interface::screens::pod::queue::Held;
use serde_json::{Value, json};

/// How long an answered move is kept when the host's list never shows it.
pub const SETTLE: Duration = Duration::from_millis(1500);

/// How long a change may wait for the host before its row shows that it is waiting
/// (`WAIT_MS` of lib/motion.ts).
pub const WAIT: Duration = Duration::from_millis(180);

/// A row in the hand, and where it was taken: the top the first upcoming row has in the window
/// when the list is not scrolled (the list's own scroll comes with every event of the carry),
/// and how far down its own row the pointer took it.
#[derive(Clone, Debug, PartialEq)]
pub struct Carried {
    pub base: f32,
    pub grip: f32,
    pub held: Held,
}

/// The link being pasted for a queue row (`pod/Queue.svelte`, `attaching`): the row, the field
/// the link is typed in, and what the last try said.
#[derive(Debug)]
pub struct Attach {
    pub item: String,
    pub field: std::cell::RefCell<Field>,
    pub notice: Option<String>,
}

impl Attach {
    pub fn new(item: &str) -> Self {
        Self { item: item.to_owned(), field: std::cell::RefCell::new(Field::new("")), notice: None }
    }
}

/// A place among the other rows, named by its neighbours and never by a number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Next,
    End,
    Between { after: String, before: String },
}

impl Place {
    /// The place for the row `id` to stand at `index` among the rows that are not it.
    pub fn at(rows: &[Item], id: &str, index: usize) -> Self {
        let others: Vec<&Item> = rows.iter().filter(|row| row.id != id).collect();
        match (index.checked_sub(1).and_then(|at| others.get(at)), others.get(index)) {
            (None, _) => Self::Next,
            (_, None) => Self::End,
            (Some(after), Some(before)) => {
                Self::Between { after: after.id.clone(), before: before.id.clone() }
            }
        }
    }

    /// As the Pod's command names it.
    pub fn json(&self) -> Value {
        match self {
            Self::Next => json!({"at": "next"}),
            Self::End => json!({"at": "end"}),
            Self::Between { after, before } => {
                json!({"at": "between", "after": after, "before": before})
            }
        }
    }

    /// Where the place is among `ids` as the host finds it: the index to insert at, or none
    /// when the rows it names are gone.
    fn index(&self, ids: &[String]) -> Option<usize> {
        let at = |id: &str| ids.iter().position(|other| other == id);
        match self {
            Self::Next => Some(0),
            Self::End => Some(ids.len()),
            Self::Between { after, before } => match at(after) {
                Some(found) => Some(found + 1),
                None => at(before),
            },
        }
    }
}

/// A change this side asked the Pod for and has no answer to yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub key: u64,
    pub item: String,
    pub place: Place,
    /// When the host agreed. The move is dropped a moment after, if its list never shows it.
    pub answered: Option<Instant>,
    /// When it was asked for.
    pub asked: Instant,
    /// The row is to be removed: the list shows it where it is until the host has said so.
    pub remove: bool,
}

/// The rows with a change that the host has not answered for longer than a moment.
pub fn waiting(moves: &[Move], now: Instant) -> std::collections::HashSet<String> {
    moves
        .iter()
        .filter(|each| each.answered.is_none() && now.duration_since(each.asked) >= WAIT)
        .map(|each| each.item.clone())
        .collect()
}

/// When the first change that is not yet late becomes so.
pub fn next_late(moves: &[Move], now: Instant) -> Option<Instant> {
    moves
        .iter()
        .filter(|each| each.answered.is_none() && now.duration_since(each.asked) < WAIT)
        .map(|each| each.asked + WAIT)
        .min()
}

/// The order of `ids` with one move carried out. Unchanged when the row or its place is gone.
fn moved(ids: &[String], item: &str, place: &Place) -> Vec<String> {
    if !ids.iter().any(|id| id == item) {
        return ids.to_vec();
    }
    let mut rest: Vec<String> = ids.iter().filter(|id| *id != item).cloned().collect();
    match place.index(&rest) {
        Some(index) => {
            rest.insert(index, item.to_owned());
            rest
        }
        None => ids.to_vec(),
    }
}

/// The host's rows as this side shows them: every move still unanswered carried out on top,
/// in the order it was asked for. `None` when nothing changes.
pub fn replay(rows: &[Item], moves: &[Move]) -> Option<Vec<Item>> {
    let mut ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
    let mut changed = false;
    for each in moves.iter().filter(|each| !each.remove) {
        let next = moved(&ids, &each.item, &each.place);
        changed |= next != ids;
        ids = next;
    }
    changed.then(|| {
        ids.iter().filter_map(|id| rows.iter().find(|row| &row.id == id).cloned()).collect()
    })
}

/// Whether the host's rows already show what a move asked for, so that it has nothing left to
/// say: the row stands in its place, or is gone.
pub fn shown(rows: &[Item], each: &Move) -> bool {
    let ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
    if !ids.contains(&each.item) {
        return true;
    }
    !each.remove && moved(&ids, &each.item, &each.place) == ids
}

#[cfg(test)]
mod tests {
    use super::{Move, Place, WAIT, next_late, replay, shown, waiting};
    use orca_interface::pod::Item;
    use std::time::{Duration, Instant};

    fn rows(ids: &[&str]) -> Vec<Item> {
        ids.iter().map(|id| Item { id: (*id).to_owned(), ..Item::default() }).collect()
    }

    fn order(rows: &[Item]) -> Vec<&str> {
        rows.iter().map(|row| row.id.as_str()).collect()
    }

    fn ask(item: &str, place: Place) -> Move {
        Move {
            key: 1,
            item: item.to_owned(),
            place,
            answered: None,
            asked: Instant::now(),
            remove: false,
        }
    }

    #[test]
    fn a_row_waits_for_the_host_after_180_ms_and_a_removal_stays_in_the_list() {
        let list = rows(&["a", "b", "c"]);
        let mut gone = ask("b", Place::End);
        gone.remove = true;
        assert!(replay(&list, std::slice::from_ref(&gone)).is_none());
        assert!(!shown(&list, &gone));
        assert!(shown(&rows(&["a", "c"]), &gone));
        let at = gone.asked;
        let moves = [gone];
        assert!(waiting(&moves, at + Duration::from_millis(179)).is_empty());
        assert!(waiting(&moves, at + WAIT).contains("b"));
        assert_eq!(next_late(&moves, at), Some(at + WAIT));
        assert_eq!(next_late(&moves, at + WAIT), None);
        // An answered one is not waiting.
        let mut answered = moves[0].clone();
        answered.answered = Some(at);
        assert!(waiting(&[answered], at + WAIT).is_empty());
    }

    #[test]
    fn a_place_names_the_neighbours_it_was_dropped_between() {
        let list = rows(&["a", "b", "c", "d"]);
        assert_eq!(Place::at(&list, "d", 0), Place::Next);
        assert_eq!(Place::at(&list, "a", 3), Place::End);
        assert_eq!(
            Place::at(&list, "d", 1),
            Place::Between { after: "a".into(), before: "b".into() }
        );
    }

    #[test]
    fn a_move_asked_for_shows_before_the_host_has_answered() {
        let list = rows(&["a", "b", "c", "d"]);
        let move_d = ask("d", Place::Between { after: "a".into(), before: "b".into() });
        let shown_list = replay(&list, &[move_d]).expect("the order changes");
        assert_eq!(order(&shown_list), ["a", "d", "b", "c"]);
        assert!(replay(&list, &[]).is_none());
    }

    #[test]
    fn a_move_whose_neighbours_are_gone_leaves_the_list_as_it_is() {
        let list = rows(&["a", "b"]);
        let lost = ask("a", Place::Between { after: "x".into(), before: "y".into() });
        assert!(replay(&list, &[lost]).is_none());
        let vanished = ask("z", Place::End);
        assert!(replay(&list, &[vanished]).is_none());
    }

    #[test]
    fn a_move_is_shown_when_the_host_has_the_row_in_its_place_or_not_at_all() {
        let list = rows(&["a", "d", "b", "c"]);
        let done = ask("d", Place::Between { after: "a".into(), before: "b".into() });
        assert!(shown(&list, &done));
        let not_yet = ask("c", Place::Next);
        assert!(!shown(&list, &not_yet));
        assert!(shown(&list, &ask("gone", Place::End)));
    }
}
