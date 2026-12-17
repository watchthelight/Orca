// <wtl> project: orca | file: apps/native/src/queue_news.rs | author: watchthelight </wtl>
//! What the queue says to a screen reader (pod/Queue.svelte, `news`, `movesSaid`, `said`): what
//! the others added, removed and moved, where this side's own moves ended up, and what a
//! cancelled move says. The reading of two queues is in orca_interface's `news`; what stands
//! here is what carries across views: the last queue of the host, this side's moves that
//! have not been told yet, and the clear and the shuffle and the balance it asked for itself.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use orca_interface::pod::{Item, PodView};
use orca_interface::screens::pod::news::{Held, Unsaid, held_of, lines_of, moves_to_say};
use orca_interface::screens::pod::words;

use crate::reorder::{self, Move, SETTLE};

/// How long a row somebody else touched stays lit (`FRESH_MS`).
pub const FRESH: Duration = Duration::from_millis(1400);

#[derive(Debug, Default)]
pub struct Watch {
    /// The last queue of the host that was read, and the rows it had.
    held: Option<Held>,
    rows: Vec<Item>,
    rev: Option<u64>,
    /// This side's moves that have not been told yet.
    unsaid: Vec<Unsaid>,
    /// This side's own clear and shuffle that the host's list has not shown yet.
    clears: Vec<Instant>,
    shuffles: Vec<Instant>,
    balances: Vec<Instant>,
    /// The live region's words: what the reader is told of the queue.
    pub said: String,
    /// Rows somebody else just added or moved, lit for a moment (`fresh`), and until when.
    pub fresh: HashSet<String>,
    pub fresh_until: Option<Instant>,
}

/// Takes one mark of this side's own whole change, if there is a fresh one.
fn take(marks: &mut Vec<Instant>, now: Instant) -> bool {
    marks.retain(|at| now.duration_since(*at) < SETTLE + Duration::from_secs(1));
    if marks.is_empty() {
        return false;
    }
    marks.remove(0);
    true
}

impl Watch {
    /// A move of a row was asked for (`intend`): it is told once the host has settled it.
    pub fn moved(&mut self, item: &str) {
        if !self.unsaid.iter().any(|row| row.item == item) {
            self.unsaid.push(Unsaid { item: item.to_owned(), accepted: false });
        }
    }

    /// The host agreed to a move of this row.
    pub fn accepted(&mut self, item: &str) {
        for row in self.unsaid.iter_mut().filter(|row| row.item == item) {
            row.accepted = true;
        }
    }

    /// This side asked for the queue to be cleared, or shuffled.
    pub fn cleared(&mut self, now: Instant) {
        self.clears.push(now);
    }

    pub fn shuffled(&mut self, now: Instant) {
        self.shuffles.push(now);
    }

    /// This side asked for the queue to be balanced.
    pub fn balanced(&mut self, now: Instant) {
        self.balances.push(now);
    }

    /// Says something to the reader now.
    pub fn say(&mut self, text: String) {
        self.said = text;
    }

    /// Reads the host's queue again: what the others did since the last one, and the moves of
    /// this side that are settled. `moves` are the changes asked for and not shown yet.
    pub fn observe(&mut self, view: &PodView, moves: &[Move], now: Instant) {
        if self.fresh_until.is_some_and(|until| now >= until) {
            self.fresh.clear();
            self.fresh_until = None;
        }
        let queue = &view.queue;
        // Ahead of the host: nothing in this view says what the host agreed to.
        if queue.unanswered > 0 {
            return;
        }
        let ids: Vec<String> = queue.upcoming.iter().map(|row| row.id.clone()).collect();
        // What this side asked for that the host's list does not show yet.
        let pending: Vec<&Move> = moves
            .iter()
            .filter(|each| !(each.answered.is_some() && reorder::shown(&queue.upcoming, each)))
            .collect();
        let own: HashSet<String> = moves.iter().map(|each| each.item.clone()).collect();
        let mut lines = Vec::new();
        if self.rev != Some(queue.rev) {
            let before = self.held.replace(held_of(view));
            let before_rows = std::mem::replace(&mut self.rows, queue.upcoming.clone());
            self.rev = Some(queue.rev);
            if let Some(before) = before {
                let clears = &mut self.clears;
                let shuffles = &mut self.shuffles;
                let balances = &mut self.balances;
                let (said, touched) = lines_of(
                    view,
                    &before,
                    &before_rows,
                    &own,
                    &mut || take(clears, now),
                    &mut || take(shuffles, now),
                    &mut || take(balances, now),
                );
                lines = said;
                if !touched.is_empty() {
                    self.fresh = touched.into_iter().collect();
                    self.fresh_until = Some(now + FRESH);
                }
            }
        }
        let pending_items: HashSet<String> = pending.iter().map(|each| each.item.clone()).collect();
        let (say, keep) = moves_to_say(&self.unsaid, &pending_items, &ids);
        self.unsaid = keep;
        for (item, at) in say {
            if let Some(row) = queue.upcoming.get(at).filter(|row| row.id == item) {
                lines.push(words::moved(&row.track.title, at + 1));
            }
        }
        if !lines.is_empty() {
            self.said = lines.join(". ");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orca_interface::pod::{Queue, Track};

    fn row(id: &str, title: &str, by: u8) -> Item {
        Item {
            id: id.into(),
            added_by: by,
            track: Track { title: title.into(), ..Track::default() },
            ..Item::default()
        }
    }

    fn view(rev: u64, rows: Vec<Item>) -> PodView {
        PodView {
            you: 0,
            queue: Queue { rev, upcoming: rows, ..Queue::default() },
            ..PodView::default()
        }
    }

    #[test]
    fn the_first_queue_is_read_and_says_nothing_and_a_row_the_others_added_is_told() {
        let mut watch = Watch::default();
        let now = Instant::now();
        watch.observe(&view(1, vec![row("a", "One", 0)]), &[], now);
        assert_eq!(watch.said, "");
        let mut after = view(2, vec![row("a", "One", 0), row("b", "Two", 1)]);
        after.guests = vec![orca_interface::pod::Participant {
            id: 1,
            name: "Sam".into(),
            ..orca_interface::pod::Participant::default()
        }];
        watch.observe(&after, &[], now);
        assert_eq!(watch.said, "Sam added Two");
        // The row is lit for a moment, and goes out after it.
        assert!(watch.fresh.contains("b"));
        watch.observe(&after, &[], now + FRESH);
        assert!(watch.fresh.is_empty());
    }

    #[test]
    fn a_row_the_others_took_away_and_a_move_of_one_row_are_told() {
        let mut watch = Watch::default();
        let now = Instant::now();
        let rows = vec![row("a", "One", 0), row("b", "Two", 0), row("c", "Three", 0)];
        watch.observe(&view(1, rows.clone()), &[], now);
        watch.observe(&view(2, vec![rows[0].clone(), rows[2].clone()]), &[], now);
        assert_eq!(watch.said, "Two was removed");
        watch.observe(&view(3, vec![rows[2].clone(), rows[0].clone()]), &[], now);
        // Two rows swapped: neither is the one that moved.
        assert_eq!(watch.said, "Three and One changed places");
    }

    #[test]
    fn a_move_of_this_side_is_told_once_with_the_place_the_host_gave() {
        let mut watch = Watch::default();
        let now = Instant::now();
        let rows = vec![row("a", "One", 0), row("b", "Two", 0), row("c", "Three", 0)];
        watch.observe(&view(1, rows.clone()), &[], now);
        watch.moved("c");
        watch.accepted("c");
        let ask = Move {
            key: 1,
            item: "c".into(),
            place: reorder::Place::Next,
            answered: Some(now),
            asked: now,
            remove: false,
        };
        watch.observe(
            &view(2, vec![rows[2].clone(), rows[0].clone(), rows[1].clone()]),
            &[ask],
            now,
        );
        assert_eq!(watch.said, "Three moved to position 1");
        watch.said.clear();
        watch.observe(&view(3, vec![rows[2].clone(), rows[0].clone(), rows[1].clone()]), &[], now);
        assert_eq!(watch.said, "");
    }

    #[test]
    fn a_balance_is_told_as_a_balance_by_this_side_and_by_the_others() {
        let mut watch = Watch::default();
        let now = Instant::now();
        let before = vec![row("a", "One", 0), row("b", "Two", 0), row("c", "Three", 1)];
        let after = vec![before[0].clone(), before[2].clone(), before[1].clone()];
        watch.observe(&view(1, before.clone()), &[], now);
        watch.balanced(now);
        watch.observe(&view(2, after.clone()), &[], now);
        assert_eq!(watch.said, "Queue balanced");
        assert!(watch.fresh.is_empty());
        // The same change that this side did not ask for.
        let mut watch = Watch::default();
        watch.observe(&view(1, before), &[], now);
        watch.observe(&view(2, after), &[], now);
        assert_eq!(watch.said, "The queue was balanced");
        assert_eq!(watch.fresh.len(), 2);
    }

    #[test]
    fn this_sides_own_clear_is_told_as_cleared() {
        let mut watch = Watch::default();
        let now = Instant::now();
        watch.observe(&view(1, vec![row("a", "One", 0)]), &[], now);
        watch.cleared(now);
        watch.observe(&view(2, Vec::new()), &[], now);
        assert_eq!(watch.said, "Queue cleared");
    }
}
