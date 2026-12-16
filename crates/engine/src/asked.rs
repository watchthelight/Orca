// <wtl> project: orca | file: crates/engine/src/asked.rs | author: watchthelight </wtl>
//! This side's answers to "who can play these tracks?" (minor 7).
//!
//! Someone in the Pod looks at a few tracks that are not in the queue and asks about them. This
//! side says whether its own catalog has them, and it says so track by track as it finds out:
//! an answer goes out with what is known so far and `Pending` for the rest, and again when
//! more is known. The session keeps the newest answer of each person, so a side of 2.5.0,
//! which answered once at the end, reads these the same way.
//!
//! It is a yes or a no and nothing more (2.5.1). What is known without asking is said at once:
//! a track that carries this service's own id, one matched before, one answered a moment ago.
//! The rest is asked of the catalog by ISRC, as many tracks in one call as the catalog takes,
//! and only what the codes did not find is searched by text. The version to play, its place in
//! its album and its cover are looked up when a track is queued, not here.
//!
//! The newest question of a person is the only one worked on: work for an older one, or for
//! somebody who left, is dropped. A catalog that could not be asked or did not answer in time
//! leaves the track as not known, which is `Pending`: no answer is not a no.

use std::{collections::HashMap, sync::Arc, time::Duration};

use orca_catalog::Resolver;
use orca_protocol::{AvailabilityState, ParticipantId, ProviderRef, Track};
use orca_session::Asks;
use serde::Serialize;
use tokio::{
    sync::{Semaphore, mpsc},
    task::{AbortHandle, JoinSet},
    time::{Instant, timeout, timeout_at},
};

use crate::event::{Local, Sink};

/// Questions to the catalog that run at the same time, for every open question of the Pod
/// together. Each is one request to the service, or one to the player's page: six at a time
/// is what a person who types in the player's own search field can cause, and the queue's own
/// lookups, which decide what plays, are not held up by it.
const AT_ONCE: usize = 6;
/// A question to the catalog that takes longer than this leaves its tracks as not known.
const LIMIT: Duration = Duration::from_secs(20);
/// Answers that come within this of each other go out as one. The host lets a guest send
/// twenty actions a second, and what a listener presses has to fit into that as well.
const GATHER: Duration = Duration::from_millis(100);

/// What this side's own open question came to so far, for the interface.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WhoHas {
    /// The tracks of the question, each by the first id it carries.
    pub tracks: Vec<Option<ProviderRef>>,
    /// The answers that are in, by who gave them.
    pub answers: Vec<HasView>,
}

/// One person's answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HasView {
    /// Who answered.
    pub who: ParticipantId,
    /// One state for each track of the question, in its order. `pending` is "not known".
    pub found: Vec<AvailabilityState>,
}

impl WhoHas {
    /// The open question of `you` in `asks`, if there is one.
    pub(crate) fn of(asks: &Asks, you: ParticipantId) -> Option<Self> {
        let ask = asks.question(you)?;
        Some(Self {
            tracks: ask.tracks.iter().map(|track| track.refs.first().cloned()).collect(),
            answers: asks
                .answers(you)
                .into_iter()
                .map(|(who, found)| HasView { who, found: found.to_vec() })
                .collect(),
        })
    }
}

/// A question this side took up.
struct Taken {
    n: u32,
    work: AbortHandle,
}

/// The work on other people's questions, and the number of this side's own.
pub(crate) struct Asked {
    resolver: Arc<Resolver>,
    sink: Sink,
    /// The turns at the catalog, shared by every question.
    gate: Arc<Semaphore>,
    taken: HashMap<ParticipantId, Taken>,
    /// The number of this side's last question.
    last: u32,
}

impl Asked {
    pub(crate) fn new(resolver: Arc<Resolver>, sink: Sink) -> Self {
        let gate = Arc::new(Semaphore::new(AT_ONCE));
        Self { resolver, sink, gate, taken: HashMap::new(), last: 0 }
    }

    /// The number for this side's next question.
    pub(crate) fn next(&mut self) -> u32 {
        self.last = self.last.wrapping_add(1);
        self.last
    }

    /// Brings the work in line with the open questions: one that is gone or replaced is
    /// dropped, a new one is taken up. This side's own question is answered like any other.
    pub(crate) fn follow(&mut self, asks: &Asks) {
        self.taken.retain(|who, taken| {
            let open = asks.question(*who).is_some_and(|ask| ask.n == taken.n);
            if !open {
                taken.work.abort();
            }
            open
        });
        for (asker, ask) in asks.questions() {
            if self.taken.contains_key(&asker) {
                continue;
            }
            let (resolver, sink) = (Arc::clone(&self.resolver), Arc::clone(&self.sink));
            let gate = Arc::clone(&self.gate);
            let (n, tracks) = (ask.n, ask.tracks.clone());
            let work = tokio::spawn(async move {
                let tell = |found: &[AvailabilityState]| {
                    sink(Local::Looked { asker, n, found: found.to_vec() });
                };
                look(resolver, gate, tracks, tell).await;
            });
            self.taken.insert(asker, Taken { n, work: work.abort_handle() });
        }
    }

    /// Whether an answer that is ready is for a question this side still works on.
    pub(crate) fn still(&self, asker: ParticipantId, n: u32) -> bool {
        self.taken.get(&asker).is_some_and(|taken| taken.n == n)
    }

    /// The Pod is over, or this side is out of it.
    pub(crate) fn stop(&mut self) {
        for (_, taken) in self.taken.drain() {
            taken.work.abort();
        }
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Finds out which of the tracks the catalog has and tells it as it goes: `tell` gets every
/// track's state in the order asked, `Pending` for what is not known yet, each time more is
/// known.
async fn look(
    resolver: Arc<Resolver>,
    gate: Arc<Semaphore>,
    tracks: Vec<Track>,
    mut tell: impl FnMut(&[AvailabilityState]),
) {
    let mut found = vec![AvailabilityState::Pending; tracks.len()];
    // What is known without asking.
    let mut open = Vec::new();
    for (at, track) in tracks.iter().enumerate() {
        match resolver.known(track) {
            Some(state) => found[at] = state,
            None => open.push(at),
        }
    }
    let mut told = found.iter().any(|state| *state != AvailabilityState::Pending);
    if told {
        tell(&found);
    }
    if open.is_empty() {
        // Nothing to ask and nothing known: that is said once, so the asker has this side's
        // answer and does not wait for one.
        if !told {
            tell(&found);
        }
        return;
    }

    let tracks = Arc::new(tracks);
    let (said, mut hear) = mpsc::unbounded_channel::<(usize, AvailabilityState)>();
    // Dropped with this task, which ends every question that still runs.
    let mut running = JoinSet::new();
    let (coded, plain): (Vec<usize>, Vec<usize>) =
        open.into_iter().partition(|at| Resolver::has_code(&tracks[*at]));
    for some in coded.chunks(resolver.isrcs_at_once()) {
        let some = some.to_vec();
        let (resolver, gate) = (Arc::clone(&resolver), Arc::clone(&gate));
        let (tracks, said) = (Arc::clone(&tracks), said.clone());
        running.spawn(async move {
            let answers = {
                let _turn = gate.acquire().await;
                let wanted: Vec<&Track> = some.iter().map(|at| &tracks[*at]).collect();
                timeout(LIMIT, resolver.has_by_isrc(&wanted)).await
            };
            let Ok(answers) = answers else { return };
            // What the codes did not find is searched by text, each track for itself.
            let mut left = JoinSet::new();
            for (at, answer) in some.into_iter().zip(answers) {
                match answer {
                    Some(state) => {
                        let _ = said.send((at, state));
                    }
                    None => {
                        let (resolver, gate) = (Arc::clone(&resolver), Arc::clone(&gate));
                        left.spawn(by_text(resolver, gate, Arc::clone(&tracks), at, said.clone()));
                    }
                }
            }
            while left.join_next().await.is_some() {}
        });
    }
    for at in plain {
        let (resolver, gate) = (Arc::clone(&resolver), Arc::clone(&gate));
        running.spawn(by_text(resolver, gate, Arc::clone(&tracks), at, said.clone()));
    }
    drop(said);

    while let Some((at, state)) = hear.recv().await {
        found[at] = state;
        // Whatever else is known a moment later goes out with it.
        let until = Instant::now() + GATHER;
        while let Ok(Some((at, state))) = timeout_at(until, hear.recv()).await {
            found[at] = state;
        }
        tell(&found);
        told = true;
    }
    // Every question ended without a word: said once, as above.
    if !told {
        tell(&found);
    }
}

/// One track searched by its text. Nothing is said when the catalog could not be asked or did
/// not answer in time: the track stays not known.
async fn by_text(
    resolver: Arc<Resolver>,
    gate: Arc<Semaphore>,
    tracks: Arc<Vec<Track>>,
    at: usize,
    said: mpsc::UnboundedSender<(usize, AvailabilityState)>,
) {
    let _turn = gate.acquire().await;
    if let Ok(state) = timeout(LIMIT, resolver.has_by_text(&tracks[at])).await
        && state != AvailabilityState::Pending
    {
        let _ = said.send((at, state));
    }
}
