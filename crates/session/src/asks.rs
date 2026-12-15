// <wtl> project: orca | file: crates/session/src/asks.rs | author: watchthelight </wtl>
//! Who can play a track that is not in the queue yet (minor 7).
//!
//! Someone looks at a few tracks, in a search for one, and asks the Pod about them. The host
//! passes the question to everyone, every side looks the tracks up in its own catalog and
//! answers, and the host passes the answers on. This is the record of it that the host and
//! every guest keep alike: the newest question of each person and the answers to it. Nothing
//! of it outlives the Pod, and none of it touches the queue.

use std::collections::BTreeMap;

use orca_protocol::{AvailabilityState, ParticipantId, Track};

/// One person's question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    /// The number the asker gave it.
    pub n: u32,
    /// The tracks it is about.
    pub tracks: Vec<Track>,
}

/// The questions that are open, and their answers.
#[derive(Clone, Debug, Default)]
pub struct Asks {
    asked: BTreeMap<ParticipantId, Ask>,
    /// By asker, then by who answered.
    answers: BTreeMap<(ParticipantId, ParticipantId), Vec<AvailabilityState>>,
}

impl Asks {
    /// Someone asked. Their older question and its answers are gone; a question without
    /// tracks only takes the older one back.
    pub fn asked(&mut self, who: ParticipantId, n: u32, tracks: Vec<Track>) {
        self.answers.retain(|(asker, _), _| *asker != who);
        if tracks.is_empty() {
            self.asked.remove(&who);
        } else {
            self.asked.insert(who, Ask { n, tracks });
        }
    }

    /// Someone answered. Whether the answer fits a question that is still open: one for an
    /// older question, or with another number of tracks, is dropped.
    pub fn answered(
        &mut self,
        who: ParticipantId,
        asker: ParticipantId,
        n: u32,
        found: Vec<AvailabilityState>,
    ) -> bool {
        let fits =
            self.asked.get(&asker).is_some_and(|ask| ask.n == n && ask.tracks.len() == found.len());
        if fits {
            self.answers.insert((asker, who), found);
        }
        fits
    }

    /// Someone left the Pod: their question, and what they answered to others.
    pub fn left(&mut self, who: ParticipantId) {
        self.asked.remove(&who);
        self.answers.retain(|(asker, by), _| *asker != who && *by != who);
    }

    /// Every open question, by who asks.
    pub fn questions(&self) -> impl Iterator<Item = (ParticipantId, &Ask)> {
        self.asked.iter().map(|(who, ask)| (*who, ask))
    }

    /// One person's open question.
    #[must_use]
    pub fn question(&self, who: ParticipantId) -> Option<&Ask> {
        self.asked.get(&who)
    }

    /// The answers to one person's open question, by who answered.
    #[must_use]
    pub fn answers(&self, asker: ParticipantId) -> Vec<(ParticipantId, &[AvailabilityState])> {
        self.answers
            .iter()
            .filter(|((to, _), _)| *to == asker)
            .map(|((_, who), found)| (*who, found.as_slice()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use orca_protocol::{AvailabilityState::*, ParticipantId, Track};

    use super::Asks;

    fn track(title: &str) -> Track {
        Track {
            artwork: None,
            isrc: None,
            title: title.to_owned(),
            artists: vec!["Someone".to_owned()],
            album: None,
            version: None,
            duration_ms: 180_000,
            explicit: None,
            year: None,
            refs: Vec::new(),
        }
    }

    const HOST: ParticipantId = ParticipantId::HOST;
    const GUEST: ParticipantId = ParticipantId::GUEST;

    #[test]
    fn an_answer_counts_for_the_question_it_names() {
        let mut asks = Asks::default();
        asks.asked(HOST, 1, vec![track("a"), track("b")]);
        assert!(asks.answered(GUEST, HOST, 1, vec![Matched, Unavailable]));
        assert_eq!(asks.answers(HOST), [(GUEST, [Matched, Unavailable].as_slice())]);
        // Another number of tracks than the question has, and a question nobody asked.
        assert!(!asks.answered(GUEST, HOST, 1, vec![Matched]));
        assert!(!asks.answered(HOST, GUEST, 1, vec![Matched]));
    }

    #[test]
    fn a_new_question_takes_the_place_of_the_old_one() {
        let mut asks = Asks::default();
        asks.asked(HOST, 1, vec![track("a")]);
        assert!(asks.answered(GUEST, HOST, 1, vec![Matched]));
        asks.asked(HOST, 2, vec![track("b")]);
        assert!(asks.answers(HOST).is_empty(), "the old answers went with the old question");
        // An answer to the old question arrives late.
        assert!(!asks.answered(GUEST, HOST, 1, vec![Matched]));
        assert!(asks.answered(GUEST, HOST, 2, vec![Unavailable]));
    }

    #[test]
    fn a_question_without_tracks_takes_it_back() {
        let mut asks = Asks::default();
        asks.asked(HOST, 1, vec![track("a")]);
        asks.asked(HOST, 2, Vec::new());
        assert!(asks.question(HOST).is_none());
        assert_eq!(asks.questions().count(), 0);
    }

    #[test]
    fn whoever_leaves_takes_their_question_and_answers_along() {
        let mut asks = Asks::default();
        asks.asked(HOST, 1, vec![track("a")]);
        asks.asked(GUEST, 1, vec![track("b")]);
        assert!(asks.answered(GUEST, HOST, 1, vec![Matched]));
        assert!(asks.answered(HOST, GUEST, 1, vec![Matched]));
        asks.left(GUEST);
        assert!(asks.question(GUEST).is_none());
        assert!(asks.answers(HOST).is_empty());
        assert!(asks.question(HOST).is_some());
    }
}
