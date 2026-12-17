// <wtl> project: orca | file: crates/balance/src/lib.rs | author: watchthelight </wtl>
//! The order that gives everybody equal turns (docs/decisions/0026-queue-balance.md).
//!
//! The rule, for the upcoming tracks in the order they stand and the person who added each:
//!
//! 1. Each person's tracks keep their own relative order.
//! 2. The people take turns in rounds. Round one holds the first track of each person who has
//!    any, round two the second track of each person who has two, and so on.
//! 3. Inside a round the people stand in the order of their first upcoming track, so the person
//!    whose track is next stays first and the track that is about to play does not change.
//!
//! The result does not depend on the clock, on a random number or on who asked, so the host and
//! anybody who wants to know what the host will do (the interface, to say that the queue is
//! balanced already) get the same answer from the same list. Applying the rule to its own result
//! changes nothing.
//!
//! The function knows nothing of queues: a row is an id of any kind and a key for the person.
//! A track whose adder cannot be told is given the key `None` by a caller that uses
//! `Option<_>` keys, and those tracks take turns as one more person.

/// The rows in the order that gives each person equal turns.
pub fn order<I: Clone, K: Copy + Eq>(rows: &[(I, K)]) -> Vec<I> {
    // One lane for each person, in the order of their first row; each lane keeps its own order.
    let mut lanes: Vec<(K, Vec<&I>)> = Vec::new();
    for (id, who) in rows {
        match lanes.iter_mut().find(|(known, _)| known == who) {
            Some((_, lane)) => lane.push(id),
            None => lanes.push((*who, vec![id])),
        }
    }
    let rounds = lanes.iter().map(|(_, lane)| lane.len()).max().unwrap_or(0);
    let mut out = Vec::with_capacity(rows.len());
    for round in 0..rounds {
        out.extend(lanes.iter().filter_map(|(_, lane)| lane.get(round)).map(|id| (*id).clone()));
    }
    out
}

/// How many different people the rows come from.
pub fn people<I, K: Copy + Eq>(rows: &[(I, K)]) -> usize {
    let mut seen: Vec<K> = Vec::new();
    for (_, who) in rows {
        if !seen.contains(who) {
            seen.push(*who);
        }
    }
    seen.len()
}

/// Whether the rows already stand in the order [`order`] gives: nothing to do, so the button is
/// off and no request is sent.
pub fn is_balanced<I: Clone + PartialEq, K: Copy + Eq>(rows: &[(I, K)]) -> bool {
    order(rows).iter().eq(rows.iter().map(|(id, _)| id))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows from a word of pairs: a letter is one row and the digit after it is the person.
    /// "a0b1c0" is a by 0, b by 1, c by 0.
    fn rows(spec: &str) -> Vec<(char, u8)> {
        let chars: Vec<char> = spec.chars().collect();
        chars.chunks(2).map(|pair| (pair[0], pair[1] as u8 - b'0')).collect()
    }

    fn said(spec: &str) -> String {
        order(&rows(spec)).into_iter().collect()
    }

    #[test]
    fn nothing_and_one_person_stay_as_they_are() {
        assert_eq!(said(""), "");
        assert_eq!(said("a0"), "a");
        assert_eq!(said("a0b0c0d0"), "abcd");
        assert!(is_balanced(&rows("a0b0c0")));
        assert!(is_balanced(&rows("")));
    }

    #[test]
    fn two_people_with_uneven_counts_take_turns_until_one_runs_out() {
        // Person 0 added a b c d, person 1 added e f.
        assert_eq!(said("a0b0c0d0e1f1"), "aebfcd");
        // Person 1's track is next, so person 1 starts the rounds.
        assert_eq!(said("e1a0b0f1c0d0"), "eafbcd");
        assert_eq!(said("e1f1a0b0c0d0"), "eafbcd");
    }

    #[test]
    fn three_people_stand_in_the_order_of_their_first_track() {
        // Lanes: 1:[a], 0:[c b g], 2:[d e f].
        assert_eq!(said("a1c0b0d2e2f2g0"), "acdbegf");
    }

    #[test]
    fn equal_counts_keep_the_order_of_the_lanes_in_every_round() {
        assert_eq!(said("a0b1c2d0e1f2"), "abcdef");
        assert_eq!(said("a0b0c1d1"), "acbd");
    }

    #[test]
    fn the_first_track_does_not_change() {
        for spec in ["a2b0c1d2", "z5y1x1w5", "a0b0b1"] {
            let list = rows(spec);
            assert_eq!(order(&list)[0], list[0].0, "{spec}");
        }
    }

    #[test]
    fn a_track_whose_adder_is_unknown_takes_turns_as_one_more_person() {
        let list: Vec<(char, Option<u8>)> =
            vec![('a', Some(0)), ('b', None), ('c', None), ('d', Some(1)), ('e', None)];
        // Lanes: 0:[a], none:[b c e], 1:[d].
        assert_eq!(order(&list).into_iter().collect::<String>(), "abdce");
        assert_eq!(people(&list), 3);
    }

    #[test]
    fn a_list_that_is_balanced_says_so_and_a_list_that_is_not_does_not() {
        assert!(is_balanced(&rows("a0b1c0d1")));
        assert!(is_balanced(&rows("a0b1c2")));
        assert!(is_balanced(&rows("a0b1c0d0")));
        assert!(!is_balanced(&rows("a0b0c1")));
        assert!(!is_balanced(&rows("a0b0c1d1")));
    }

    #[test]
    fn the_result_keeps_each_persons_order_and_applying_it_again_changes_nothing() {
        // A fixed run of lists from a small generator, no random numbers.
        let mut state = 12345u64;
        let mut next = move |below: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % below
        };
        for _ in 0..500 {
            let count = next(12) as usize;
            let list: Vec<(usize, u8)> = (0..count).map(|id| (id, next(5) as u8)).collect();
            let once = order(&list);
            let mut sorted = once.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..count).collect::<Vec<_>>());
            for who in 0..5u8 {
                let theirs: Vec<usize> =
                    list.iter().filter(|(_, by)| *by == who).map(|(id, _)| *id).collect();
                let kept: Vec<usize> =
                    once.iter().copied().filter(|id| theirs.contains(id)).collect();
                assert_eq!(kept, theirs);
            }
            let again: Vec<(usize, u8)> = once.iter().map(|id| (*id, list[*id].1)).collect();
            assert_eq!(order(&again), once);
            assert!(is_balanced(&again));
        }
    }
}
