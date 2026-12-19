// <wtl> project: orca | file: crates/engine/src/library.rs | author: watchthelight </wtl>
//! What this side's own service has for the items in the queue.
//!
//! Every item is looked up once in this side's catalog, the current one first. The answer goes
//! two ways: the session learns whether this side can play the item, and the Pod is told what
//! was found, so both people see it. The engine keeps the catalog entry for the moment the
//! session orders a load.
//!
//! Another recording than the one the Pod names is only offered. It plays once the listener
//! takes it. A track the listener names by hand plays as well, and is reported as another
//! recording unless the catalog's own entry says it is the same.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use orca_catalog::{CatalogError, CatalogTrack, ResolveReport, Resolver, Source, matching};
use orca_players::{Expect, LoadRequest, valid_track_id};
use orca_protocol::{
    Availability, AvailabilityState, ItemId, OpId, ParticipantId, ProviderKind, ProviderRef, Track,
};
use orca_queue::Queue;
use orca_session::Playable;
use tokio::time::timeout;

use crate::{
    command::Refusal,
    event::{Local, Reply, Sink},
    pace::Bucket,
    view::{Lookup, Mine, OtherRecording},
};

/// Lookups that run at the same time.
const LOOKUPS_AT_ONCE: usize = 3;
/// A lookup that takes longer than this counts as not finished.
const LOOKUP_LIMIT: Duration = Duration::from_secs(45);
/// A lookup whose catalog could not be asked or did not answer is asked again this much later,
/// in microseconds, times the number of the try: a player that is busy loading a track answers
/// late, and a player that was closed may be open a moment later.
const AGAIN_US: u64 = 3_000_000;
/// The longest wait between two tries while the player may just be starting.
const AGAIN_MOST_US: u64 = 15_000_000;
/// After this many tries the player is not just starting: the lookup is asked at a slow pace,
/// for as long as its item is in the queue. It is never given up: no answer is not a no, and
/// a track that was called unavailable after three tries in 18 seconds stayed that way for the
/// whole Pod when the player took longer than that to start (2.2.0, the owner's report of
/// 2026-12-15).
const AGAIN_QUICK_TRIES: u8 = 10;
/// The slow pace.
const AGAIN_SLOW_US: u64 = 60_000_000;

/// How long after a try that got no answer the next one is made, in microseconds.
fn again_after(tries: u8) -> u64 {
    if tries > AGAIN_QUICK_TRIES {
        AGAIN_SLOW_US
    } else {
        AGAIN_US.saturating_mul(u64::from(tries.max(1))).min(AGAIN_MOST_US)
    }
}
/// How often the Pod is told about one item before the engine stops trying.
const REPORT_TRIES: u8 = 3;
/// What was found is told to the Pod at this pace at most. The host takes 20 intents a second
/// from a guest, and the listener's own actions need their share of that.
const REPORTS_PER_SECOND: u32 = 10;
/// Reports that go out in one go.
const REPORT_BURST: u32 = 20;

/// What the catalog said about a track the listener named by hand.
#[derive(Debug)]
pub(crate) enum Looked {
    /// Its entry.
    Entry(Box<CatalogTrack>),
    /// It has no track with this id.
    Unknown,
    /// There is no catalog to ask, or it did not answer.
    NoCatalog,
}

/// Something the session has to be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Whether this side can play an item.
    Playable {
        /// The item.
        item: ItemId,
        /// Whether it can.
        playable: Playable,
    },
    /// What this side found for an item, for the Pod's record.
    Report {
        /// The item.
        item: ItemId,
        /// What was found.
        availability: Availability,
    },
}

#[derive(Debug)]
struct Found {
    availability: Availability,
    track: Option<CatalogTrack>,
    /// The listener named the track.
    by_hand: bool,
    /// Nothing is known about the length of the track, so the player's is not compared.
    loose: bool,
}

#[derive(Debug)]
struct Entry {
    wanted: Track,
    /// The lookup whose answer counts.
    stamp: u64,
    looking: bool,
    found: Option<Found>,
    /// The listener took the other recording.
    accepted: bool,
    /// What the session was last told.
    told: Playable,
    /// A report is on its way to the host.
    flying: bool,
    tries: u8,
    /// When a lookup that got no answer is asked again, on the engine's clock.
    again_at: Option<u64>,
    /// How often it was asked again.
    agains: u8,
    /// Who waits for the answer about a track named by hand.
    attaching: Option<Reply>,
}

impl Entry {
    fn new(wanted: Track) -> Self {
        Self {
            wanted,
            stamp: 0,
            looking: false,
            found: None,
            accepted: false,
            told: Playable::Unknown,
            flying: false,
            tries: 0,
            again_at: None,
            agains: 0,
            attaching: None,
        }
    }

    fn playable(&self) -> Playable {
        match &self.found {
            None => Playable::Unknown,
            Some(found) if found.track.is_none() => Playable::No,
            Some(found) => match found.availability.state {
                AvailabilityState::Matched => Playable::Yes,
                AvailabilityState::Alternative if self.accepted || found.by_hand => Playable::Yes,
                _ => Playable::No,
            },
        }
    }
}

/// Sends an event when it is dropped without having sent one: a task that ends early still
/// answers.
struct Fallback {
    sink: Sink,
    event: Option<Local>,
}

impl Fallback {
    fn send(mut self, event: Local) {
        self.event = None;
        (self.sink)(event);
    }
}

impl Drop for Fallback {
    fn drop(&mut self) {
        if let Some(event) = self.event.take() {
            (self.sink)(event);
        }
    }
}

/// The catalog side of an engine.
pub(crate) struct Library {
    provider: ProviderKind,
    resolver: Arc<Resolver>,
    sink: Sink,
    entries: HashMap<ItemId, Entry>,
    /// Reports on their way to the host, by the intent that carries them.
    ops: HashMap<OpId, ItemId>,
    running: usize,
    stamps: u64,
    bucket: Option<Bucket>,
    /// A report waits for the pace to allow it.
    held: bool,
    /// The answers to what people ask about tracks that are not queued (minor 7).
    pub(crate) asked: crate::asked::Asked,
}

impl Library {
    /// Whether reports to the Pod are spread over time from now on: a guest's are, the
    /// host's are not. Changed when a side changes its role in a Pod (minor 8).
    pub(crate) fn set_paced(&mut self, paced: bool) {
        if paced != self.bucket.is_some() {
            self.bucket = paced.then(|| Bucket::new(REPORTS_PER_SECOND, REPORT_BURST));
        }
    }

    /// A library on `resolver`. With `paced`, reports to the Pod are spread over time.
    pub(crate) fn new(resolver: Arc<Resolver>, sink: Sink, paced: bool) -> Self {
        Self {
            provider: resolver.provider(),
            asked: crate::asked::Asked::new(Arc::clone(&resolver), Arc::clone(&sink)),
            resolver,
            sink,
            entries: HashMap::new(),
            ops: HashMap::new(),
            running: 0,
            stamps: 0,
            bucket: paced.then(|| Bucket::new(REPORTS_PER_SECOND, REPORT_BURST)),
            held: false,
        }
    }

    /// Brings the entries in line with the queue, starts lookups, and says what the session has
    /// to be told. `me` is this side's seat. Without `reporting` nothing is told to the Pod.
    pub(crate) fn steps(
        &mut self,
        now: u64,
        queue: &Queue,
        me: ParticipantId,
        reporting: bool,
    ) -> Vec<Step> {
        // The order lookups start in: what plays, what comes next, then what was played.
        let order: Vec<ItemId> = queue
            .current()
            .into_iter()
            .chain(queue.upcoming())
            .chain(queue.history().rev())
            .map(|item| {
                self.entries.entry(item.id).or_insert_with(|| Entry::new(item.track.clone()));
                item.id
            })
            .collect();
        if self.entries.len() != order.len() {
            let here: HashSet<ItemId> = order.iter().copied().collect();
            self.entries.retain(|id, entry| {
                let stays = here.contains(id);
                if !stays && let Some(reply) = entry.attaching.take() {
                    let _ = reply.send(Err(Refusal::NoItem));
                }
                stays
            });
            self.ops.retain(|_, item| here.contains(item));
        }

        for id in &order {
            if self.running >= LOOKUPS_AT_ONCE {
                break;
            }
            let Some(entry) = self.entries.get_mut(id) else { continue };
            // A lookup starts for an item that was never asked about, and for one whose
            // time to be asked again has come. One that waits for that time is left alone,
            // whether it has an earlier answer or none.
            let due = match entry.again_at {
                Some(at) => now >= at,
                None => entry.found.is_none(),
            };
            if entry.looking || !due {
                continue;
            }
            entry.again_at = None;
            self.stamps += 1;
            entry.stamp = self.stamps;
            entry.looking = true;
            self.running += 1;
            let (item, stamp) = (*id, entry.stamp);
            let resolver = Arc::clone(&self.resolver);
            let wanted = entry.wanted.clone();
            let fallback = Fallback {
                sink: Arc::clone(&self.sink),
                event: Some(Local::Resolved { item, stamp, report: None }),
            };
            tokio::spawn(async move {
                let report = timeout(LOOKUP_LIMIT, resolver.resolve_detailed(&wanted)).await.ok();
                fallback.send(Local::Resolved { item, stamp, report });
            });
        }

        let mut steps = Vec::new();
        for id in &order {
            let Some(entry) = self.entries.get_mut(id) else { continue };
            let playable = entry.playable();
            if playable != entry.told {
                entry.told = playable;
                steps.push(Step::Playable { item: *id, playable });
            }
        }
        self.held = false;
        if !reporting {
            return steps;
        }
        for item in queue.line() {
            let Some(entry) = self.entries.get_mut(&item.id) else { continue };
            let Some(found) = &entry.found else { continue };
            let availability = found.availability;
            if *item.availability.get(me) == availability
                || entry.flying
                || entry.tries >= REPORT_TRIES
            {
                continue;
            }
            if let Some(bucket) = &mut self.bucket
                && !bucket.take(now)
            {
                self.held = true;
                break;
            }
            entry.tries += 1;
            entry.flying = true;
            steps.push(Step::Report { item: item.id, availability });
        }
        steps
    }

    /// When a report that was held back can go.
    pub(crate) fn wake(&mut self, now: u64) -> Option<u64> {
        let again = self.entries.values().filter_map(|entry| entry.again_at).min();
        let report = self.bucket.as_mut().filter(|_| self.held).map(|bucket| bucket.ready_at(now));
        [again, report].into_iter().flatten().min()
    }

    /// Host: the report about `item` was dealt with.
    pub(crate) fn reported(&mut self, item: ItemId) {
        if let Some(entry) = self.entries.get_mut(&item) {
            entry.flying = false;
        }
    }

    /// Guest: the report about `item` went out as the intent `op`.
    pub(crate) fn sent(&mut self, item: ItemId, op: OpId) {
        self.ops.insert(op, item);
    }

    /// Guest: an intent was answered. `true` when it was one of the library's reports.
    pub(crate) fn answered(&mut self, op: OpId) -> bool {
        let Some(item) = self.ops.remove(&op) else { return false };
        self.reported(item);
        true
    }

    /// Guest: the Pod is reachable again. What could not be told before is told now.
    pub(crate) fn rejoined(&mut self) {
        self.ops.clear();
        for entry in self.entries.values_mut() {
            entry.flying = false;
            entry.tries = 0;
        }
    }

    /// A lookup ended.
    pub(crate) fn resolved(
        &mut self,
        now: u64,
        item: ItemId,
        stamp: u64,
        report: Option<ResolveReport>,
    ) {
        self.running = self.running.saturating_sub(1);
        let Some(entry) = self.entries.get_mut(&item) else { return };
        if entry.stamp != stamp {
            return;
        }
        entry.looking = false;
        entry.tries = 0;
        // No answer is not a no: a lookup that ran out of time, or whose catalog could not be
        // asked or did not answer, is asked again later.
        // A side with no catalog to ask at all is another matter: that does not change by
        // waiting, and its listener names the track by hand.
        let answer = report.filter(|report| {
            report.resolution.found.is_some()
                || report.source == Source::NoLookup
                || !report.cause.as_ref().is_some_and(CatalogError::passes)
        });
        let Some(report) = answer else {
            // What was known before stands, and with nothing known the item stays one that is
            // being looked for: this side has not learned that it cannot play it, and the Pod
            // is not told so.
            entry.agains = entry.agains.saturating_add(1);
            entry.again_at = Some(now.saturating_add(again_after(entry.agains)));
            return;
        };
        entry.again_at = None;
        entry.agains = 0;
        entry.found = Some(Found {
            availability: report.resolution.availability,
            track: report.resolution.found,
            by_hand: report.source == Source::Manual,
            loose: false,
        });
    }

    /// The listener named a track of their own service for an item. The answer to `reply`
    /// comes when the catalog has been asked.
    pub(crate) fn attach(&mut self, item: ItemId, link: ProviderRef, reply: Reply) {
        let refuse = |reply: Reply, why| {
            let _ = reply.send(Err(why));
        };
        if link.provider != self.provider {
            return refuse(reply, Refusal::WrongService);
        }
        if !valid_track_id(self.provider, &link.id) {
            return refuse(
                reply,
                Refusal::Invalid { what: "not a track id of this service".into() },
            );
        }
        let Some(entry) = self.entries.get_mut(&item) else {
            return refuse(reply, Refusal::NoItem);
        };
        if entry.attaching.is_some() {
            return refuse(reply, Refusal::Busy);
        }
        self.stamps += 1;
        entry.stamp = self.stamps;
        entry.attaching = Some(reply);
        let stamp = entry.stamp;
        let resolver = Arc::clone(&self.resolver);
        let fallback = Fallback {
            sink: Arc::clone(&self.sink),
            event: Some(Local::Attached {
                item,
                stamp,
                link: link.clone(),
                looked: Looked::NoCatalog,
            }),
        };
        tokio::spawn(async move {
            let looked = match timeout(LOOKUP_LIMIT, resolver.entry(&link.id)).await {
                Ok(Ok(Some(entry))) => Looked::Entry(Box::new(entry)),
                Ok(Ok(None)) => Looked::Unknown,
                Ok(Err(_)) | Err(_) => Looked::NoCatalog,
            };
            fallback.send(Local::Attached { item, stamp, link, looked });
        });
    }

    /// The catalog answered about a track named by hand.
    pub(crate) fn attached(&mut self, item: ItemId, stamp: u64, link: ProviderRef, looked: Looked) {
        let Some(entry) = self.entries.get_mut(&item) else { return };
        if entry.stamp != stamp {
            return;
        }
        // A lookup that was running when the listener named the track no longer counts.
        entry.looking = false;
        let reply = entry.attaching.take();
        let found = match looked {
            Looked::Unknown => {
                if let Some(reply) = reply {
                    let _ = reply.send(Err(Refusal::NoSuchTrack));
                }
                return;
            }
            Looked::Entry(track) => {
                // The catalog's own description decides whether it is the same recording.
                let verdict = matching::score(&entry.wanted, &track.track);
                let availability = match verdict.state {
                    AvailabilityState::Matched => Availability {
                        state: AvailabilityState::Matched,
                        confidence: Some(verdict.confidence),
                    },
                    _ => Availability {
                        state: AvailabilityState::Alternative,
                        confidence: Some(verdict.confidence),
                    },
                };
                self.resolver.remember_choice(&entry.wanted, &track, availability);
                Found { availability, track: Some(*track), by_hand: true, loose: false }
            }
            Looked::NoCatalog => {
                // Nothing says what the track is. It is described by what the Pod wants, and
                // the player's report at load has to agree in title and artist.
                let mut track = entry.wanted.clone();
                track.refs.retain(|other| other.provider != link.provider);
                track.refs.push(link);
                Found {
                    availability: Availability {
                        state: AvailabilityState::Alternative,
                        confidence: Some(0),
                    },
                    track: Some(CatalogTrack { track, album_id: None, steps: None, artwork: None }),
                    by_hand: true,
                    loose: true,
                }
            }
        };
        entry.found = Some(found);
        entry.tries = 0;
        if let Some(reply) = reply {
            let _ = reply.send(Ok(()));
        }
    }

    /// The listener takes the other recording that was found for an item.
    pub(crate) fn accept(&mut self, item: ItemId) -> Result<(), Refusal> {
        let entry = self.entries.get_mut(&item).ok_or(Refusal::NoItem)?;
        let offered = entry.found.as_ref().is_some_and(|found| {
            found.availability.state == AvailabilityState::Alternative && found.track.is_some()
        });
        if !offered {
            return Err(Refusal::NoAlternative);
        }
        entry.accepted = true;
        Ok(())
    }

    /// Items that were not found are looked up once more.
    pub(crate) fn retry(&mut self) {
        for entry in self.entries.values_mut() {
            let missing = entry
                .found
                .as_ref()
                .is_some_and(|found| found.availability.state == AvailabilityState::Unavailable);
            if missing && !entry.looking {
                entry.found = None;
            }
            // One that waits to be asked again is asked now.
            if entry.found.is_none() && !entry.looking {
                entry.again_at = None;
                entry.agains = 0;
            }
            entry.tries = 0;
        }
    }

    /// What to hand the player for an item, when this side can play it.
    /// (The expected title carries the catalog's version, see [`shown_title`].)
    pub(crate) fn request(&self, item: ItemId, start_ms: u32) -> Option<LoadRequest> {
        let entry = self.entries.get(&item)?;
        if entry.playable() != Playable::Yes {
            return None;
        }
        let found = entry.found.as_ref()?;
        let track = found.track.as_ref()?;
        Some(LoadRequest {
            id: track.id_in(self.provider)?.to_owned(),
            steps: track.steps.unwrap_or(0),
            start_ms,
            expect: Expect {
                title: shown_title(&track.track.title, track.track.version.as_deref()),
                artists: track.track.artists.clone(),
                duration_ms: if found.loose { 0 } else { track.track.duration_ms },
            },
        })
    }

    /// What the interface is shown about an item.
    pub(crate) fn mine(&self, item: ItemId) -> Mine {
        let looking =
            Mine { lookup: Lookup::Looking, by_hand: false, other: None, artwork: None, id: None };
        let Some(entry) = self.entries.get(&item) else { return looking };
        // The cover the adding side sent shows from the start, and stays: this side's own catalog
        // only gives one where none came, so a row never changes its picture along the way.
        let sent = entry.wanted.artwork.as_deref().and_then(orca_catalog::cover_address);
        let Some(found) = &entry.found else { return Mine { artwork: sent, ..looking } };
        let lookup = match (found.availability.state, entry.playable()) {
            (AvailabilityState::Alternative, Playable::No) if found.track.is_some() => {
                Lookup::Offered
            }
            (_, Playable::Yes) => Lookup::Ready,
            _ => Lookup::Unavailable,
        };
        let other = found
            .track
            .as_ref()
            .filter(|_| found.availability.state == AvailabilityState::Alternative && !found.loose)
            .map(|track| OtherRecording {
                title: track.track.title.clone(),
                artists: track.track.artists.clone(),
                version: track.track.version.clone(),
                duration_ms: track.track.duration_ms,
            });
        Mine {
            lookup,
            by_hand: found.by_hand,
            other,
            artwork: sent.or_else(|| found.track.as_ref().and_then(|track| track.artwork.clone())),
            id: found
                .track
                .as_ref()
                .filter(|_| lookup == Lookup::Ready)
                .and_then(|track| track.id_in(self.provider))
                .map(str::to_owned),
        }
    }
}

/// The title a player shows for a track: the catalog's title with its version in brackets.
/// TIDAL keeps "resonance" and "midwest emo version" apart in its catalog and shows
/// "resonance (midwest emo version)" in its player and the media controls; a version the title
/// already names is not added twice.
fn shown_title(title: &str, version: Option<&str>) -> String {
    match version.map(str::trim).filter(|v| !v.is_empty()) {
        Some(version) if !title.to_lowercase().contains(&version.to_lowercase()) => {
            format!("{title} ({version})")
        }
        _ => title.to_owned(),
    }
}

#[cfg(test)]
mod again_tests {
    use super::{AGAIN_MOST_US, AGAIN_QUICK_TRIES, AGAIN_SLOW_US, again_after};

    #[test]
    fn the_first_tries_come_close_together_and_none_is_the_last() {
        assert_eq!(again_after(1), 3_000_000);
        assert_eq!(again_after(2), 6_000_000);
        assert_eq!(again_after(5), AGAIN_MOST_US);
        assert_eq!(again_after(AGAIN_QUICK_TRIES), AGAIN_MOST_US);
        assert_eq!(again_after(AGAIN_QUICK_TRIES + 1), AGAIN_SLOW_US);
        assert_eq!(again_after(u8::MAX), AGAIN_SLOW_US);
        // A player that takes two minutes to start is asked eleven times in them.
        let asked = (1..=u8::MAX).scan(0_u64, |at, tries| {
            *at += again_after(tries);
            Some(*at)
        });
        assert_eq!(asked.take_while(|at| *at <= 120_000_000).count(), 10);
    }
}

#[cfg(test)]
mod shown_title_tests {
    use super::shown_title;

    #[test]
    fn the_version_goes_in_brackets_once() {
        assert_eq!(
            shown_title("resonance", Some("midwest emo version")),
            "resonance (midwest emo version)"
        );
        assert_eq!(shown_title("resonance", None), "resonance");
        assert_eq!(shown_title("resonance", Some("  ")), "resonance");
        assert_eq!(shown_title("Song (Live)", Some("Live")), "Song (Live)");
    }
}
