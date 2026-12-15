// <wtl> project: orca | file: crates/engine/src/asked.rs | author: watchthelight </wtl>
//! This side's answers to "who can play these tracks?" (minor 7).
//!
//! Someone in the Pod looks at a few tracks that are not in the queue and asks about them. This
//! side looks them up in its own catalog, a few at a time, and answers once it knows about all
//! of them. The newest question of a person is the only one worked on: work for an older one,
//! or for somebody who left, is dropped.
//!
//! The answer says what the catalog said and nothing else. A catalog that could not be asked
//! or did not answer in time leaves the track as not known, which is `Pending`: no answer is
//! not a no.

use std::{collections::HashMap, sync::Arc, time::Duration};

use orca_catalog::{CatalogError, ResolveReport, Resolver, Source};
use orca_protocol::{AvailabilityState, ParticipantId, ProviderRef, Track};
use orca_session::Asks;
use serde::Serialize;
use tokio::{
    sync::Semaphore,
    task::{AbortHandle, JoinSet},
    time::timeout,
};

use crate::event::{Local, Sink};

/// Lookups for one question that run at the same time. The queue's own lookups come first:
/// they decide what plays.
const AT_ONCE: usize = 2;
/// A lookup that takes longer than this is left as not known.
const LIMIT: Duration = Duration::from_secs(20);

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
    taken: HashMap<ParticipantId, Taken>,
    /// The number of this side's last question.
    last: u32,
}

impl Asked {
    pub(crate) fn new(resolver: Arc<Resolver>, sink: Sink) -> Self {
        Self { resolver, sink, taken: HashMap::new(), last: 0 }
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
            let (n, tracks) = (ask.n, ask.tracks.clone());
            let work = tokio::spawn(async move {
                let found = look(resolver, tracks).await;
                sink(Local::Looked { asker, n, found });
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

/// Looks every track up, [`AT_ONCE`] at a time, and says what was found, in the order asked.
async fn look(resolver: Arc<Resolver>, tracks: Vec<Track>) -> Vec<AvailabilityState> {
    let mut found = vec![AvailabilityState::Pending; tracks.len()];
    let gate = Arc::new(Semaphore::new(AT_ONCE));
    // Dropped with this task, which ends every lookup that still runs.
    let mut running = JoinSet::new();
    for (at, track) in tracks.into_iter().enumerate() {
        let (resolver, gate) = (Arc::clone(&resolver), Arc::clone(&gate));
        running.spawn(async move {
            let _turn = gate.acquire().await;
            let report = timeout(LIMIT, resolver.resolve_detailed(&track)).await.ok();
            (at, state_of(report.as_ref()))
        });
    }
    while let Some(done) = running.join_next().await {
        if let Ok((at, state)) = done
            && let Some(slot) = found.get_mut(at)
        {
            *slot = state;
        }
    }
    found
}

/// What a lookup says about a track: found as it is, found as another recording, not there, or
/// not known because the catalog could not be asked.
fn state_of(report: Option<&ResolveReport>) -> AvailabilityState {
    let Some(report) = report else { return AvailabilityState::Pending };
    if report.resolution.found.is_some() {
        return match report.resolution.availability.state {
            AvailabilityState::Alternative => AvailabilityState::Alternative,
            _ => AvailabilityState::Matched,
        };
    }
    let not_asked = report.source == Source::NoLookup
        || report.cause.as_ref().is_some_and(CatalogError::passes);
    if not_asked { AvailabilityState::Pending } else { AvailabilityState::Unavailable }
}
