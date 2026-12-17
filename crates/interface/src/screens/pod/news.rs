// <wtl> project: orca | file: crates/interface/src/screens/pod/news.rs | author: watchthelight </wtl>
//! What a screen reader is told of the queue as it changes (lib/queue.ts, `changeOf`, `newsOf`,
//! `movesToSay`, and the lines of pod/Queue.svelte, `news` and `movesSaid`): what the others
//! added, removed and moved, and where this side's own moves ended up. Said through a polite
//! live region. Nothing here draws anything.

use std::collections::HashSet;

use super::words;
use crate::pod::{Item, PodView};

/// What news about a queue is read from: the rows to come in their order, and every row the
/// queue holds in any part, played, playing or to come.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub upcoming: Vec<String>,
    pub known: HashSet<String>,
}

/// The queue of a view as news is read from it (`heldOf`).
pub fn held_of(view: &PodView) -> Held {
    let queue = &view.queue;
    let mut known: HashSet<String> = queue.history.iter().map(|item| item.id.clone()).collect();
    if let Some(current) = &queue.current {
        known.insert(current.id.clone());
    }
    known.extend(queue.upcoming.iter().map(|item| item.id.clone()));
    Held { upcoming: queue.upcoming.iter().map(|item| item.id.clone()).collect(), known }
}

/// What changed between two orders of the host's rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// The one row that changed places among the rows both orders have.
    pub moved: Option<String>,
    /// Two neighbours that changed places with each other, as they now stand. The two orders
    /// cannot say which of them was carried, so neither is named as moved.
    pub swapped: Option<(String, String)>,
    /// More than one row changed places: a shuffle.
    pub reordered: bool,
}

/// Reads one change of the list from its two orders. A single row that was carried somewhere
/// else is named. Two neighbours that changed places are named as a swap, because carrying the
/// one down and carrying the other up give the same two orders. When no single row explains the
/// new order, it counts as reordered.
pub fn change_of(before: &[String], after: &[String]) -> Change {
    let was: HashSet<&str> = before.iter().map(String::as_str).collect();
    let is: HashSet<&str> = after.iter().map(String::as_str).collect();
    let old: Vec<&str> = before.iter().map(String::as_str).filter(|id| is.contains(id)).collect();
    let now: Vec<&str> = after.iter().map(String::as_str).filter(|id| was.contains(id)).collect();
    let Some(at) = old.iter().enumerate().position(|(index, id)| Some(id) != now.get(index)) else {
        return Change::default();
    };
    // The first place the two orders differ holds the row that left it or the row that came in.
    let explains = |candidate: &str| -> bool {
        let left: Vec<&str> = old.iter().copied().filter(|id| *id != candidate).collect();
        let right: Vec<&str> = now.iter().copied().filter(|id| *id != candidate).collect();
        left == right
    };
    let (left, came) = (old[at], now[at]);
    match (explains(left), explains(came)) {
        (true, true) => {
            Change { swapped: Some((came.to_owned(), left.to_owned())), ..Change::default() }
        }
        (true, false) => Change { moved: Some(left.to_owned()), ..Change::default() },
        (false, true) => Change { moved: Some(came.to_owned()), ..Change::default() },
        (false, false) => Change { reordered: true, ..Change::default() },
    }
}

/// What the other listeners did between two queues of the host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    /// Rows that are new to the queue. A track that comes back from what was played is not.
    pub added: Vec<String>,
    /// Rows that left the queue altogether. A track whose turn came is not one.
    pub removed: Vec<String>,
    pub change: Change,
}

/// Reads what the others did from two queues the host described. Both have to be the host's
/// own: a queue with this side's unanswered requests drawn in says what was asked for, not what
/// the host holds. `own` names the rows this side changed itself between the two, and they are
/// left out, so its own move is not told as somebody else's and does not hide a move that
/// somebody else made in the same step.
pub fn news_of(before: &Held, after: &Held, own: &HashSet<String>) -> News {
    let added = after.upcoming.iter().filter(|id| !before.known.contains(*id)).cloned().collect();
    let removed = before
        .upcoming
        .iter()
        .filter(|id| !after.known.contains(*id) && !own.contains(*id))
        .cloned()
        .collect();
    let without = |ids: &[String]| -> Vec<String> {
        ids.iter().filter(|id| !own.contains(*id)).cloned().collect()
    };
    News {
        added,
        removed,
        change: change_of(&without(&before.upcoming), &without(&after.upcoming)),
    }
}

/// A row this side moved, whose move has not been said yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Unsaid {
    pub item: String,
    /// The host agreed to at least one of this side's moves of the row.
    pub accepted: bool,
}

/// Which of this side's moves can be said now, and which wait. A row's move is said once: when
/// no change of this side for that row is still on its way or waiting to show in the host's
/// list, and with the place the host's list gives the row then, counted from 0. So a second
/// move that the host refuses cannot leave a place said that the row never had. A row whose
/// every move was refused is dropped without a word, and so is a row that is gone.
pub fn moves_to_say(
    unsaid: &[Unsaid],
    pending: &HashSet<String>,
    host: &[String],
) -> (Vec<(String, usize)>, Vec<Unsaid>) {
    let mut say = Vec::new();
    let mut keep = Vec::new();
    for row in unsaid {
        if pending.contains(&row.item) {
            keep.push(row.clone());
            continue;
        }
        if let (true, Some(at)) = (row.accepted, host.iter().position(|id| *id == row.item)) {
            say.push((row.item.clone(), at));
        }
    }
    (say, keep)
}

/// The lines for what the others did, as the page says them. `own_clear` and `own_shuffle` say
/// that this side asked for the clear or the shuffle the host's list now shows: they are
/// consumed when told. The second of what comes back is the rows that were touched, which
/// the page lights for a moment (`fresh`).
pub fn lines_of(
    view: &PodView,
    before: &Held,
    before_rows: &[Item],
    own: &HashSet<String>,
    own_clear: &mut dyn FnMut() -> bool,
    own_shuffle: &mut dyn FnMut() -> bool,
) -> (Vec<String>, Vec<String>) {
    let rows = &view.queue.upcoming;
    let after = held_of(view);
    let news = news_of(before, &after, own);
    let by_id = |id: &str| rows.iter().find(|row| row.id == id);
    let mut lines = Vec::new();
    let mut touched: Vec<String> = Vec::new();
    let theirs: Vec<&Item> = news
        .added
        .iter()
        .filter_map(|id| by_id(id))
        .filter(|row| row.added_by != view.you)
        .collect();
    if let Some(first) = theirs.first() {
        let adder = super::seat(view, first.added_by).map_or("", |who| who.name.as_str());
        let same = theirs.iter().all(|row| row.added_by == first.added_by);
        if !adder.is_empty() && same {
            lines.push(if theirs.len() == 1 {
                words::added_by_other(adder, &first.track.title)
            } else {
                words::added_many_by_other(adder, theirs.len())
            });
        }
        touched.extend(theirs.iter().map(|row| row.id.clone()));
    }
    let gone = &news.removed;
    if !gone.is_empty() && rows.is_empty() && own_clear() {
        // This side cleared the queue, and the host's queue is empty.
        lines.push(words::CLEARED.to_owned());
    } else if gone.len() == 1 {
        if let Some(row) = before_rows.iter().find(|row| row.id == gone[0]) {
            lines.push(words::removed_from_queue(&row.track.title));
        }
    } else if gone.len() > 1 {
        lines.push(words::removed_many(gone.len()));
    }
    if let Some(id) = &news.change.moved
        && let Some(at) = rows.iter().position(|row| &row.id == id)
    {
        lines.push(words::moved(&rows[at].track.title, at + 1));
        touched.push(id.clone());
    }
    // Two neighbours that changed places: the orders do not say which of them was carried, so
    // both are named and neither is called the one that moved.
    if let Some((upper, lower)) = &news.change.swapped
        && let (Some(upper), Some(lower)) = (by_id(upper), by_id(lower))
    {
        lines.push(words::swapped(&upper.track.title, &lower.track.title));
        touched.push(upper.id.clone());
        touched.push(lower.id.clone());
    }
    // An order that no single row explains: a shuffle, or several moves that came in one view.
    // The list does not say which, so it is not called a shuffle. This side's own shuffle
    // needs no telling.
    if news.change.reordered && !own_shuffle() {
        lines.push(words::REORDERED.to_owned());
    }
    (lines, touched)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn one_row_carried_somewhere_else_is_named() {
        let change = change_of(&ids(&["a", "b", "c", "d"]), &ids(&["a", "c", "d", "b"]));
        assert_eq!(change.moved.as_deref(), Some("b"));
        let up = change_of(&ids(&["a", "b", "c", "d"]), &ids(&["d", "a", "b", "c"]));
        assert_eq!(up.moved.as_deref(), Some("d"));
        assert_eq!(change_of(&ids(&["a", "b"]), &ids(&["a", "b"])), Change::default());
    }

    #[test]
    fn two_neighbours_that_changed_places_are_a_swap_and_neither_is_the_one_that_moved() {
        let change = change_of(&ids(&["a", "b", "c"]), &ids(&["a", "c", "b"]));
        assert_eq!(change.swapped, Some(("c".to_owned(), "b".to_owned())));
        assert_eq!(change.moved, None);
    }

    #[test]
    fn an_order_no_single_row_explains_is_reordered() {
        let change = change_of(&ids(&["a", "b", "c", "d"]), &ids(&["c", "d", "a", "b"]));
        assert!(change.reordered);
        assert_eq!(change.moved, None);
    }

    #[test]
    fn rows_that_were_added_are_new_and_rows_this_side_changed_are_left_out() {
        let held = |upcoming: &[&str], known: &[&str]| Held {
            upcoming: ids(upcoming),
            known: known.iter().map(|id| (*id).to_owned()).collect(),
        };
        let before = held(&["a", "b"], &["a", "b", "old"]);
        // `old` comes back from what was played: not an addition. `n` is new.
        let after = held(&["a", "old", "n"], &["a", "b", "old", "n"]);
        let own: HashSet<String> = HashSet::new();
        let news = news_of(&before, &after, &own);
        assert_eq!(news.added, ids(&["n"]));
        assert!(news.removed.is_empty());
        // A row this side removed is not told as somebody else's.
        let gone = held(&["a"], &["a"]);
        let own: HashSet<String> = ids(&["b"]).into_iter().collect();
        assert!(news_of(&before, &gone, &own).removed.is_empty());
        assert_eq!(news_of(&before, &gone, &HashSet::new()).removed, ids(&["b"]));
    }

    #[test]
    fn a_move_is_said_once_when_nothing_is_pending_and_never_when_refused() {
        let unsaid = vec![
            Unsaid { item: "a".into(), accepted: true },
            Unsaid { item: "b".into(), accepted: false },
            Unsaid { item: "c".into(), accepted: true },
            Unsaid { item: "gone".into(), accepted: true },
        ];
        let pending: HashSet<String> = ids(&["c"]).into_iter().collect();
        let host = ids(&["x", "a", "b", "c"]);
        let (say, keep) = moves_to_say(&unsaid, &pending, &host);
        assert_eq!(say, vec![("a".to_owned(), 1)]);
        assert_eq!(keep, vec![Unsaid { item: "c".into(), accepted: true }]);
    }
}
