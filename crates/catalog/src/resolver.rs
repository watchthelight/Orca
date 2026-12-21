// <wtl> project: orca | file: crates/catalog/src/resolver.rs | author: watchthelight </wtl>
//! Finding this side's version of a wanted track.
//!
//! Order: the listener's choice, the provider's own id, a verified earlier mapping, then the ISRC,
//! then a text search. The best candidate wins by state first (`Matched` before `Alternative`)
//! and confidence second. Nothing here retries in a loop: a lookup that failed or found nothing is
//! remembered for [`FAILURE_TTL`], and the cause stays available through
//! [`Resolver::resolve_detailed`].

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use orca_protocol::{Availability, AvailabilityState, ProviderKind, ProviderRef, Track};
use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use crate::matching::{normalize_text, score};
use crate::sanitize::normalize_isrc;
use crate::{Catalog, CatalogError, CatalogTrack};

/// How long a failed or empty lookup is remembered before the catalog is asked again.
pub const FAILURE_TTL: Duration = Duration::from_secs(300);
/// How long a quick yes is kept ([`Resolver::known`]).
const QUICK_TTL: Duration = Duration::from_secs(600);
/// Most quick answers kept.
const MAX_QUICK: usize = 4_000;
/// Hits asked for by the text search.
const SEARCH_LIMIT: usize = 10;
/// Version of the mapping file.
const FILE_VERSION: u32 = 1;
/// Most mappings kept in memory and in the file. The oldest half is dropped beyond this.
const MAX_MAPPINGS: usize = 20_000;

/// The answer to one lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolution {
    /// `Matched`, `Alternative` or `Unavailable`, with the confidence for the first two.
    pub availability: Availability,
    /// The catalog entry to play. `None` when unavailable.
    pub found: Option<CatalogTrack>,
}

impl Resolution {
    fn unavailable() -> Self {
        Self {
            availability: Availability { state: AvailabilityState::Unavailable, confidence: None },
            found: None,
        }
    }

    fn of(state: AvailabilityState, confidence: u8, found: CatalogTrack) -> Self {
        Self {
            availability: Availability { state, confidence: Some(confidence) },
            found: Some(found),
        }
    }
}

/// Where an answer came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The listener chose this entry by hand for this exact track.
    Manual,
    /// The wanted track already carried this provider's id.
    OwnId,
    /// A mapping verified earlier.
    Cache,
    /// An ISRC lookup.
    Isrc,
    /// A text search.
    Search,
    /// A lookup that failed or found nothing, remembered from an earlier call.
    Remembered,
    /// Nothing was asked: no catalog, or it is not ready.
    NoLookup,
}

/// A [`Resolution`] with how it came about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolveReport {
    /// The answer.
    pub resolution: Resolution,
    /// Where it came from.
    pub source: Source,
    /// Why a lookup failed, when it did.
    pub cause: Option<CatalogError>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Mapping {
    id: String,
    state: String,
    confidence: u8,
}

impl Mapping {
    fn state(&self) -> Option<AvailabilityState> {
        match self.state.as_str() {
            "matched" => Some(AvailabilityState::Matched),
            "alternative" => Some(AvailabilityState::Alternative),
            _ => None,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FileBody {
    version: u32,
    /// Provider name, then key, then mapping. A key is a recording code or a track's simplified
    /// title, artists and length. A mapping is an id. No tokens and no other text.
    entries: BTreeMap<String, BTreeMap<String, Mapping>>,
}

#[derive(Debug, Default)]
struct State {
    /// Verified mappings, with the full track once it has been fetched in this run.
    mappings: HashMap<String, (Mapping, Option<CatalogTrack>)>,
    failures: HashMap<String, (Instant, Option<CatalogError>)>,
    /// Quick answers of [`Resolver::has_by_isrc`] and [`Resolver::has_by_text`], with when they
    /// were given. They are a yes or a no and never a track to play.
    quick: HashMap<String, (Instant, AvailabilityState)>,
}

/// Resolves wanted tracks against one provider's catalog.
#[derive(Debug)]
pub struct Resolver {
    catalog: Option<Arc<dyn Catalog>>,
    provider: ProviderKind,
    state: Mutex<State>,
    file: Option<PathBuf>,
    failure_ttl: Duration,
}

impl Resolver {
    /// A resolver on `catalog`.
    pub fn new(catalog: Arc<dyn Catalog>) -> Self {
        let provider = catalog.provider();
        Self {
            catalog: Some(catalog),
            provider,
            state: Mutex::new(State::default()),
            file: None,
            failure_ttl: FAILURE_TTL,
        }
    }

    /// A resolver with no catalog. Only a track that carries the provider's own id can resolve.
    pub fn offline(provider: ProviderKind) -> Self {
        Self {
            catalog: None,
            provider,
            state: Mutex::new(State::default()),
            file: None,
            failure_ttl: FAILURE_TTL,
        }
    }

    /// Keeps verified mappings in a JSON file at `path`, and loads what it holds. A missing or
    /// unreadable file starts empty.
    pub fn with_cache_file(mut self, path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let loaded = load_file(&path, self.provider);
        if let Ok(mut state) = self.state.lock() {
            for (key, mapping) in loaded {
                state.mappings.insert(key, (mapping, None));
            }
        }
        self.file = Some(path);
        self
    }

    /// Changes how long a failed lookup is remembered.
    pub fn with_failure_ttl(mut self, ttl: Duration) -> Self {
        self.failure_ttl = ttl;
        self
    }

    /// The provider whose catalog this resolver asks.
    pub const fn provider(&self) -> ProviderKind {
        self.provider
    }

    /// The catalog's entry for one of this provider's ids. `Ok(None)` when the catalog does not
    /// know the id, `Err(CatalogError::NotReady)` when there is no catalog to ask.
    pub async fn entry(&self, id: &str) -> Result<Option<CatalogTrack>, CatalogError> {
        let Some(catalog) = self.catalog.as_ref().filter(|catalog| catalog.ready()) else {
            return Err(CatalogError::NotReady);
        };
        catalog.by_id(id).await
    }

    /// Finds the best entry for `wanted`.
    pub async fn resolve(&self, wanted: &Track) -> Resolution {
        self.resolve_detailed(wanted).await.resolution
    }

    /// Like [`Resolver::resolve`], and says where the answer came from and why a lookup failed.
    pub async fn resolve_detailed(&self, wanted: &Track) -> ResolveReport {
        let report = |resolution, source, cause| ResolveReport { resolution, source, cause };
        let keys = keys_of(wanted);
        let ready = self.catalog.as_ref().is_some_and(|c| c.ready());

        if let Some(choice) = choice_key(wanted)
            && let Some(hit) = self.cached(&[choice], ready).await
        {
            return report(hit, Source::Manual, None);
        }

        // 1. The provider's own id.
        if let Some(own) = wanted.refs.iter().find(|r| r.provider == self.provider)
            && let Some(found) = self.enrich_own(own, wanted, ready).await
        {
            return report(
                Resolution::of(AvailabilityState::Matched, 100, found),
                Source::OwnId,
                None,
            );
        }

        // 2. An earlier verified mapping.
        if let Some(hit) = self.cached(&keys, ready).await {
            return report(hit, Source::Cache, None);
        }

        let Some(catalog) = self.catalog.as_ref().filter(|_| ready) else {
            return report(
                Resolution::unavailable(),
                Source::NoLookup,
                Some(CatalogError::NotReady),
            );
        };

        // 3. A recent failure is not asked again.
        if let Some(cause) = self.recent_failure(&keys) {
            return report(Resolution::unavailable(), Source::Remembered, cause);
        }

        // 4. ISRC, then text.
        let mut cause: Option<CatalogError> = None;
        let mut best: Option<(Scored, Source)> = None;
        if let Some(isrc) = wanted.isrc.as_deref().and_then(normalize_isrc) {
            match catalog.by_isrc(&isrc).await {
                Ok(list) => best = pick(wanted, list).map(|s| (s, Source::Isrc)),
                Err(e) => cause = Some(e),
            }
        }
        let certain = best.as_ref().is_some_and(|(s, _)| s.state == AvailabilityState::Matched);
        if !certain {
            let query = search_text(wanted);
            match catalog.search(&query, SEARCH_LIMIT).await {
                Ok(list) => {
                    if let Some(found) = pick(wanted, list) {
                        let better = best.as_ref().is_none_or(|(have, _)| beats(&found, have));
                        if better {
                            best = Some((found, Source::Search));
                        }
                    }
                }
                Err(e) => cause = cause.or(Some(e)),
            }
        }

        match best {
            Some((mut found, source)) => {
                // A search hit has no album position. One more lookup by id fills it in.
                if found.track.steps.is_none()
                    && found.track.album_id.is_some()
                    && let Some(id) = found.track.id_in(self.provider)
                    && let Ok(Some(full)) = catalog.by_id(id).await
                {
                    found.track = full;
                }
                self.remember(&keys, &found);
                report(Resolution::of(found.state, found.confidence, found.track), source, None)
            }
            None => {
                // A catalog that could not be asked, or did not answer, has not said no. The
                // player may be started or be done loading a moment later, so this is asked
                // again.
                if !cause.as_ref().is_some_and(CatalogError::passes) {
                    self.remember_failure(&keys, cause.clone());
                }
                report(Resolution::unavailable(), Source::Search, cause)
            }
        }
    }

    // A yes or no before a track is queued (minor 7). The full lookup above finds the entry to
    // play: the best version, its place in its album, its cover. Somebody who only looks at a
    // track in a search needs none of that, and with ten tracks on show and several people
    // answering, the full lookup made the marks take seconds. So the quick way says what is
    // known without asking, asks by ISRC for as many tracks in one call as the catalog takes,
    // stops at the first recording that carries the code, and searches by text only for what
    // is left. Nothing it finds becomes a mapping: a track that is queued is looked up in full.

    /// How many tracks one [`Resolver::has_by_isrc`] call asks about in one go.
    pub fn isrcs_at_once(&self) -> usize {
        self.catalog.as_ref().map_or(1, |catalog| catalog.isrcs_at_once()).max(1)
    }

    /// Whether `wanted` carries an ISRC to ask by.
    pub fn has_code(wanted: &Track) -> bool {
        wanted.isrc.as_deref().and_then(normalize_isrc).is_some()
    }

    /// What can be said about `wanted` without asking the catalog. `Matched` for a track that
    /// carries this provider's own id or was matched before, `Alternative` or `Unavailable`
    /// from an earlier answer, `Pending` when there is no catalog to ask. `None`: the catalog
    /// has to be asked.
    pub fn known(&self, wanted: &Track) -> Option<AvailabilityState> {
        if let Some(choice) = choice_key(wanted)
            && let Some((mapping, _)) = self.state.lock().ok()?.mappings.get(&choice)
        {
            return mapping.state();
        }
        if wanted.refs.iter().any(|r| r.provider == self.provider) {
            return Some(AvailabilityState::Matched);
        }
        let keys = keys_of(wanted);
        let ready = self.catalog.as_ref().is_some_and(|c| c.ready());
        {
            let state = self.state.lock().ok()?;
            if let Some(found) =
                keys.iter().find_map(|k| state.mappings.get(k)).and_then(|(m, _)| m.state())
            {
                return Some(found);
            }
            let quick = keys.iter().find_map(|k| state.quick.get(k)).filter(|(when, has)| {
                let ttl = if *has == AvailabilityState::Unavailable {
                    self.failure_ttl
                } else {
                    QUICK_TTL
                };
                when.elapsed() < ttl
            });
            if let Some((_, has)) = quick {
                return Some(*has);
            }
        }
        if !ready {
            return Some(AvailabilityState::Pending);
        }
        // A lookup that found nothing a moment ago is not asked again.
        self.recent_failure(&keys).map(|_| AvailabilityState::Unavailable)
    }

    /// Asks the catalog which of these tracks it has by their ISRCs, in one call where it takes
    /// several (at most [`Resolver::isrcs_at_once`] tracks). One answer for each track, in
    /// their order: `Some` when a recording with the code is there, `None` when the code found
    /// nothing or the catalog could not be asked, which leaves the text search to say.
    pub async fn has_by_isrc(&self, wanted: &[&Track]) -> Vec<Option<AvailabilityState>> {
        let nothing = || vec![None; wanted.len()];
        let Some(catalog) = self.catalog.as_ref().filter(|c| c.ready()) else { return nothing() };
        let codes: Vec<Option<String>> =
            wanted.iter().map(|track| track.isrc.as_deref().and_then(normalize_isrc)).collect();
        let mut asked: Vec<String> = codes.iter().flatten().cloned().collect();
        asked.sort();
        asked.dedup();
        if asked.is_empty() {
            return nothing();
        }
        let Ok(found) = catalog.by_isrcs(&asked).await else { return nothing() };
        wanted
            .iter()
            .zip(&codes)
            .map(|(track, code)| {
                let code = code.as_deref()?;
                let same: Vec<CatalogTrack> = found
                    .iter()
                    .filter(|one| {
                        one.track.isrc.as_deref().and_then(normalize_isrc).as_deref() == Some(code)
                    })
                    .cloned()
                    .collect();
                let has = pick(track, same)?.state;
                self.remember_quick(track, has);
                Some(has)
            })
            .collect()
    }

    /// Asks the catalog whether it has `wanted` with one text search. `Pending` when the
    /// catalog could not be asked or did not answer: no answer is not a no.
    pub async fn has_by_text(&self, wanted: &Track) -> AvailabilityState {
        let Some(catalog) = self.catalog.as_ref().filter(|c| c.ready()) else {
            return AvailabilityState::Pending;
        };
        let has = match catalog.search(&search_text(wanted), SEARCH_LIMIT).await {
            Ok(list) => {
                pick(wanted, list).map_or(AvailabilityState::Unavailable, |found| found.state)
            }
            Err(error) if error.passes() => return AvailabilityState::Pending,
            Err(_) => AvailabilityState::Unavailable,
        };
        self.remember_quick(wanted, has);
        has
    }

    fn remember_quick(&self, wanted: &Track, has: AvailabilityState) {
        if let Ok(mut state) = self.state.lock() {
            let now = Instant::now();
            if state.quick.len() >= MAX_QUICK {
                state.quick.retain(|_, (when, _)| now.duration_since(*when) < QUICK_TTL);
            }
            if state.quick.len() >= MAX_QUICK {
                state.quick.clear();
            }
            for key in keys_of(wanted) {
                state.quick.insert(key, (now, has));
            }
        }
    }

    /// The wanted track already has this provider's id. With a ready catalog the entry is fetched
    /// for its album position and artwork. Without one, or when the fetch fails, the id is trusted
    /// and the entry is built from the wanted text.
    async fn enrich_own(
        &self,
        own: &ProviderRef,
        wanted: &Track,
        ready: bool,
    ) -> Option<CatalogTrack> {
        if let Some(catalog) = self.catalog.as_ref().filter(|_| ready) {
            match catalog.by_id(&own.id).await {
                Ok(Some(found)) => return Some(found),
                Ok(None) => return None,
                Err(_) => {}
            }
        }
        Some(CatalogTrack { track: wanted.clone(), album_id: None, steps: None, artwork: None })
    }

    async fn cached(&self, keys: &[String], ready: bool) -> Option<Resolution> {
        let (key, mapping, full) = {
            let state = self.state.lock().ok()?;
            keys.iter().find_map(|k| {
                state.mappings.get(k).map(|(m, t)| (k.clone(), m.clone(), t.clone()))
            })?
        };
        let state = mapping.state()?;
        if let Some(track) = full {
            return Some(Resolution::of(state, mapping.confidence, track));
        }
        // Loaded from the file: only the id is known. Fetch the entry again.
        let catalog = self.catalog.as_ref().filter(|_| ready)?;
        match catalog.by_id(&mapping.id).await {
            Ok(Some(track)) => {
                if let Ok(mut guard) = self.state.lock() {
                    guard.mappings.insert(key, (mapping.clone(), Some(track.clone())));
                }
                Some(Resolution::of(state, mapping.confidence, track))
            }
            Ok(None) => {
                self.forget(&key);
                None
            }
            Err(_) => None,
        }
    }

    fn recent_failure(&self, keys: &[String]) -> Option<Option<CatalogError>> {
        let state = self.state.lock().ok()?;
        keys.iter().find_map(|k| {
            let (when, cause) = state.failures.get(k)?;
            (when.elapsed() < self.failure_ttl).then(|| cause.clone())
        })
    }

    fn remember_failure(&self, keys: &[String], cause: Option<CatalogError>) {
        if let Ok(mut state) = self.state.lock() {
            let now = Instant::now();
            let ttl = self.failure_ttl;
            state.failures.retain(|_, (when, _)| now.duration_since(*when) < ttl);
            for key in keys {
                state.failures.insert(key.clone(), (now, cause.clone()));
            }
        }
    }

    /// Keep a listener's selection only after the service returns its catalog entry.
    /// An in-flight automatic lookup writes different keys and cannot undo the selection.
    pub fn remember_choice(
        &self,
        wanted: &Track,
        chosen: &CatalogTrack,
        availability: Availability,
    ) {
        let Some(key) = choice_key(wanted) else { return };
        self.remember(
            &[key],
            &Scored {
                track: chosen.clone(),
                state: availability.state,
                confidence: availability.confidence.unwrap_or_default(),
            },
        );
    }

    fn remember(&self, keys: &[String], found: &Scored) {
        let Some(id) = found.track.id_in(self.provider).map(str::to_owned) else { return };
        let state = match found.state {
            AvailabilityState::Matched => "matched",
            AvailabilityState::Alternative => "alternative",
            _ => return,
        };
        let mapping = Mapping { id, state: state.to_owned(), confidence: found.confidence };
        if let Ok(mut guard) = self.state.lock() {
            if guard.mappings.len() >= MAX_MAPPINGS {
                let drop: Vec<String> =
                    guard.mappings.keys().take(MAX_MAPPINGS / 2).cloned().collect();
                for key in drop {
                    guard.mappings.remove(&key);
                }
            }
            for key in keys {
                guard.failures.remove(key);
                guard.mappings.insert(key.clone(), (mapping.clone(), Some(found.track.clone())));
            }
        }
        self.save();
    }

    fn forget(&self, key: &str) {
        if let Ok(mut guard) = self.state.lock() {
            guard.mappings.remove(key);
        }
        self.save();
    }

    /// Writes the file. A failure is ignored: the mappings are a speed-up, never the truth.
    fn save(&self) {
        let Some(path) = self.file.as_deref() else { return };
        let Ok(guard) = self.state.lock() else { return };
        let entries: BTreeMap<String, Mapping> =
            guard.mappings.iter().map(|(k, (m, _))| (k.clone(), m.clone())).collect();
        drop(guard);
        let mut all = read_body(path);
        all.version = FILE_VERSION;
        all.entries.insert(provider_name(self.provider).to_owned(), entries);
        let _ = write_atomic(path, &all);
    }
}

#[derive(Clone, Debug)]
struct Scored {
    track: CatalogTrack,
    state: AvailabilityState,
    confidence: u8,
}

fn rank(state: AvailabilityState) -> u8 {
    match state {
        AvailabilityState::Matched => 2,
        AvailabilityState::Alternative => 1,
        _ => 0,
    }
}

fn beats(a: &Scored, b: &Scored) -> bool {
    (rank(a.state), a.confidence) > (rank(b.state), b.confidence)
}

/// The best usable candidate. The first of equals wins, so the order the catalog gave holds.
fn pick(wanted: &Track, candidates: Vec<CatalogTrack>) -> Option<Scored> {
    let mut best: Option<Scored> = None;
    for candidate in candidates {
        let verdict = score(wanted, &candidate.track);
        if rank(verdict.state) == 0 {
            continue;
        }
        let scored =
            Scored { track: candidate, state: verdict.state, confidence: verdict.confidence };
        if best.as_ref().is_none_or(|have| beats(&scored, have)) {
            best = Some(scored);
        }
    }
    best
}

fn search_text(wanted: &Track) -> String {
    match wanted.artists.first() {
        Some(artist) => format!("{} {artist}", wanted.title),
        None => wanted.title.clone(),
    }
}

/// Scope a manual choice to the source recording. Artwork can change between Pods.
/// Keep source links and the literal metadata out of the saved key.
fn choice_key(track: &Track) -> Option<String> {
    use sha2::{Digest, Sha256};
    let bytes = serde_json::to_vec(&(
        &track.refs,
        &track.isrc,
        &track.title,
        &track.artists,
        &track.album,
        &track.version,
        track.duration_ms,
        track.explicit,
        track.year,
    ))
    .ok()?;
    Some(format!("choice:{}", data_encoding::HEXLOWER.encode(&Sha256::digest(bytes))))
}

/// Cache keys: the ISRC when there is one, and always the normalized text key.
fn keys_of(wanted: &Track) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(isrc) = wanted.isrc.as_deref().and_then(normalize_isrc) {
        keys.push(format!("isrc:{isrc}"));
    }
    let mut artists: Vec<String> = wanted.artists.iter().map(|a| normalize_text(a)).collect();
    artists.sort();
    let title =
        normalize_text(&format!("{} {}", wanted.title, wanted.version.as_deref().unwrap_or("")));
    keys.push(format!("t:{title}|{}|{}", artists.join(","), wanted.duration_ms / 1000));
    if let Some(explicit) = wanted.explicit {
        for key in &mut keys {
            key.push_str(if explicit { "|explicit" } else { "|clean" });
        }
    }
    keys
}

fn provider_name(provider: ProviderKind) -> &'static str {
    match provider {
        ProviderKind::Spotify => "spotify",
        ProviderKind::Tidal => "tidal",
        ProviderKind::YoutubeMusic => "youtube_music",
        ProviderKind::Qobuz => "qobuz",
        ProviderKind::AppleMusic => "apple_music",
        ProviderKind::SoundCloud => "soundcloud",
        ProviderKind::Simulated => "simulated",
        _ => "other",
    }
}

fn read_body(path: &Path) -> FileBody {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<FileBody>(&bytes).ok())
        .filter(|body| body.version == FILE_VERSION)
        .unwrap_or_default()
}

fn load_file(path: &Path, provider: ProviderKind) -> BTreeMap<String, Mapping> {
    let mut body = read_body(path);
    let mut entries = body.entries.remove(provider_name(provider)).unwrap_or_default();
    // A hand-edited or damaged file must not feed odd ids into the catalog.
    entries.retain(|_, m| {
        m.state().is_some()
            && if provider == ProviderKind::SoundCloud {
                crate::is_soundcloud_id(&m.id)
            } else {
                crate::sanitize::safe_id(&m.id).is_some()
            }
    });
    entries
}

fn write_atomic(path: &Path, body: &FileBody) -> std::io::Result<()> {
    let text = serde_json::to_vec_pretty(body).map_err(std::io::Error::other)?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SimCatalog;

    fn wanted(title: &str, artist: &str, ms: u32) -> Track {
        Track {
            artwork: None,
            isrc: None,
            title: title.to_owned(),
            artists: vec![artist.to_owned()],
            album: None,
            version: None,
            duration_ms: ms,
            explicit: None,
            year: None,
            refs: Vec::new(),
        }
    }

    fn tidal() -> Arc<SimCatalog> {
        Arc::new(
            SimCatalog::builder(ProviderKind::Tidal)
                .entry("488529245", "Subwoofer Lullaby", &["C418"], 209_000, Some("TCAAW1157071"))
                .steps(2)
                .entry(
                    "488529246",
                    "Subwoofer Lullaby (Live)",
                    &["C418"],
                    209_000,
                    Some("TCAAW1157071"),
                )
                .steps(1)
                .entry("1", "Wet Hands", &["C418"], 90_000, None)
                .entry("2", "Hallelujah", &["Pentatonix"], 213_000, None)
                .build(),
        )
    }

    fn id_of(resolution: &Resolution) -> Option<&str> {
        resolution.found.as_ref().and_then(|f| f.id_in(ProviderKind::Tidal))
    }

    #[tokio::test]
    async fn own_id_wins_without_searching() {
        let sim = tidal();
        let resolver = Resolver::new(sim.clone());
        let mut track = wanted("Whatever", "Nobody", 1000);
        track.refs.push(ProviderRef { provider: ProviderKind::Tidal, id: "1".into() });
        let report = resolver.resolve_detailed(&track).await;
        assert_eq!(report.source, Source::OwnId);
        assert_eq!(report.resolution.availability, Availability::CERTAIN);
        assert_eq!(id_of(&report.resolution), Some("1"));
        let calls = sim.calls();
        assert_eq!((calls.by_id, calls.by_isrc, calls.search), (1, 0, 0));
    }

    #[tokio::test]
    async fn own_id_works_with_no_catalog() {
        let resolver = Resolver::offline(ProviderKind::Tidal);
        let mut track = wanted("Song", "A", 200_000);
        track.refs.push(ProviderRef { provider: ProviderKind::Tidal, id: "77".into() });
        let got = resolver.resolve(&track).await;
        assert_eq!(got.availability, Availability::CERTAIN);
        assert_eq!(id_of(&got), Some("77"));
        // Another provider's id does not count.
        let mut other = wanted("Song", "A", 200_000);
        other.refs.push(ProviderRef {
            provider: ProviderKind::Spotify,
            id: "2hLRXbh7TwezpksciMibG1".into(),
        });
        let report = resolver.resolve_detailed(&other).await;
        assert_eq!(report.resolution.availability.state, AvailabilityState::Unavailable);
        assert_eq!(report.cause, Some(CatalogError::NotReady));
    }

    #[tokio::test]
    async fn a_catalog_that_is_not_ready_resolves_only_the_own_id() {
        let sim = Arc::new(
            SimCatalog::builder(ProviderKind::Tidal)
                .entry("1", "Song", &["A"], 200_000, None)
                .ready(false)
                .build(),
        );
        let resolver = Resolver::new(sim.clone());
        let got = resolver.resolve(&wanted("Song", "A", 200_000)).await;
        assert_eq!(got.availability.state, AvailabilityState::Unavailable);
        assert_eq!(sim.calls(), crate::sim::SimCalls::default());
        let mut own = wanted("Song", "A", 200_000);
        own.refs.push(ProviderRef { provider: ProviderKind::Tidal, id: "1".into() });
        assert_eq!(resolver.resolve(&own).await.availability, Availability::CERTAIN);
    }

    #[tokio::test]
    async fn isrc_comes_before_search_and_picks_the_matching_recording() {
        let sim = tidal();
        let resolver = Resolver::new(sim.clone());
        let mut track = wanted("Subwoofer Lullaby", "C418", 208_562);
        track.isrc = Some("TCAAW1157071".into());
        let report = resolver.resolve_detailed(&track).await;
        assert_eq!(report.source, Source::Isrc);
        assert_eq!(report.resolution.availability.state, AvailabilityState::Matched);
        // Both entries carry the code, so both match at 100. The one with fewer steps comes
        // first from the catalog and wins the tie.
        assert_eq!(report.resolution.availability.confidence, Some(100));
        assert_eq!(id_of(&report.resolution), Some("488529246"));
        assert_eq!(sim.calls().search, 0);
    }

    #[tokio::test]
    async fn text_search_finds_the_reference_pair_without_an_isrc() {
        let sim = tidal();
        let resolver = Resolver::new(sim.clone());
        let mut track = wanted("Subwoofer Lullaby", "C418", 208_562);
        track.refs.push(ProviderRef {
            provider: ProviderKind::Spotify,
            id: "2hLRXbh7TwezpksciMibG1".into(),
        });
        let report = resolver.resolve_detailed(&track).await;
        assert_eq!(report.source, Source::Search);
        assert_eq!(report.resolution.availability.state, AvailabilityState::Matched);
        assert_eq!(id_of(&report.resolution), Some("488529245"));
        assert!(report.resolution.availability.confidence.is_some_and(|c| c >= 90));
    }

    #[tokio::test]
    async fn only_a_different_version_gives_an_alternative() {
        let sim = Arc::new(
            SimCatalog::builder(ProviderKind::Tidal)
                .entry("9", "Hotel California (Live)", &["Eagles"], 391_000, None)
                .build(),
        );
        let resolver = Resolver::new(sim);
        let got = resolver.resolve(&wanted("Hotel California", "Eagles", 391_000)).await;
        assert_eq!(got.availability.state, AvailabilityState::Alternative);
        assert!(got.availability.confidence.is_some());
        assert_eq!(id_of(&got), Some("9"));
    }

    #[tokio::test]
    async fn a_different_artist_is_unavailable() {
        let resolver = Resolver::new(tidal());
        let got = resolver.resolve(&wanted("Hallelujah", "Jeff Buckley", 213_000)).await;
        assert_eq!(got.availability.state, AvailabilityState::Unavailable);
        assert_eq!(got.availability.confidence, None);
        assert!(got.found.is_none());
    }

    #[tokio::test]
    async fn a_verified_mapping_is_served_from_memory() {
        let sim = tidal();
        let resolver = Resolver::new(sim.clone());
        let track = wanted("Wet Hands", "C418", 90_000);
        let first = resolver.resolve(&track).await;
        let after_first = sim.calls();
        let second = resolver.resolve_detailed(&track).await;
        assert_eq!(second.source, Source::Cache);
        assert_eq!(second.resolution, first);
        assert_eq!(sim.calls(), after_first);
    }

    #[tokio::test]
    async fn a_failed_lookup_is_remembered_for_a_while() {
        let sim = Arc::new(
            SimCatalog::builder(ProviderKind::Tidal).failing(CatalogError::Status(500)).build(),
        );
        let resolver = Resolver::new(sim.clone()).with_failure_ttl(Duration::from_secs(60));
        let mut track = wanted("Song", "A", 200_000);
        track.isrc = Some("USRC17607839".into());
        let first = resolver.resolve_detailed(&track).await;
        assert_eq!(first.cause, Some(CatalogError::Status(500)));
        let calls = sim.calls();
        assert_eq!((calls.by_isrc, calls.search), (1, 1));
        let second = resolver.resolve_detailed(&track).await;
        assert_eq!(second.source, Source::Remembered);
        assert_eq!(second.cause, Some(CatalogError::Status(500)));
        assert_eq!(sim.calls(), calls);
    }

    #[tokio::test(start_paused = true)]
    async fn the_failure_memo_expires() {
        let sim = Arc::new(SimCatalog::builder(ProviderKind::Tidal).build());
        let resolver = Resolver::new(sim.clone()).with_failure_ttl(Duration::from_secs(60));
        let track = wanted("Song", "A", 200_000);
        resolver.resolve(&track).await;
        resolver.resolve(&track).await;
        assert_eq!(sim.calls().search, 1);
        tokio::time::advance(Duration::from_secs(61)).await;
        resolver.resolve(&track).await;
        assert_eq!(sim.calls().search, 2);
    }

    #[tokio::test]
    async fn the_cache_file_holds_keys_and_ids_and_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("orca-catalog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("mappings.json");
        let _ = std::fs::remove_file(&path);

        let sim = tidal();
        let resolver = Resolver::new(sim.clone()).with_cache_file(&path);
        let track = wanted("Wet Hands", "C418", 90_000);
        let first = resolver.resolve(&track).await;
        assert_eq!(first.availability.state, AvailabilityState::Matched);

        let text = std::fs::read_to_string(&path).expect("file written");
        assert!(text.contains("\"tidal\""));
        assert!(text.contains("\"id\": \"1\""));
        assert!(!text.to_lowercase().contains("token"));

        let fresh = tidal();
        let again = Resolver::new(fresh.clone()).with_cache_file(&path);
        let report = again.resolve_detailed(&track).await;
        assert_eq!(report.source, Source::Cache);
        assert_eq!(id_of(&report.resolution), Some("1"));
        let calls = fresh.calls();
        assert_eq!((calls.by_id, calls.by_isrc, calls.search), (1, 0, 0));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_damaged_cache_file_is_ignored() {
        let dir = std::env::temp_dir().join(format!("orca-catalog-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("mappings.json");
        std::fs::write(&path, "{ not json").expect("write");
        let resolver = Resolver::new(tidal()).with_cache_file(&path);
        let got = resolver.resolve(&wanted("Wet Hands", "C418", 90_000)).await;
        assert_eq!(got.availability.state, AvailabilityState::Matched);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_soundcloud_choice_keeps_its_compound_id_but_rejects_a_bad_path() {
        let path = std::env::temp_dir()
            .join(format!("orca-matches-{}.json", orca_protocol::ItemId::random()));
        let json = serde_json::json!({"version":FILE_VERSION,"entries":{"soundcloud":{
            "choice:one":{"id":"2302601423.c418:minecraft","state":"alternative","confidence":70},
            "choice:two":{"id":"123../wrong","state":"matched","confidence":90}
        }}});
        std::fs::write(&path, json.to_string()).expect("write");
        let mappings = load_file(&path, ProviderKind::SoundCloud);
        std::fs::remove_file(path).expect("remove fixture");
        assert_eq!(mappings.len(), 1);
        assert_eq!(mappings["choice:one"].id, "2302601423.c418:minecraft");
    }

    #[test]
    fn a_choice_follows_new_art_but_not_a_different_source_or_version() {
        let mut track = wanted("Song", "Artist", 180_000);
        track.refs.push(ProviderRef { provider: ProviderKind::Tidal, id: "123".into() });
        let key = choice_key(&track).expect("choice");
        track.artwork = Some("https://example.org/new.jpg".into());
        assert_eq!(choice_key(&track).as_ref(), Some(&key));
        track.refs[0].id = "456".into();
        assert_ne!(choice_key(&track).as_ref(), Some(&key));
        track.refs[0].id = "123".into();
        track.version = Some("Live".into());
        assert_ne!(choice_key(&track).as_ref(), Some(&key));
    }

    #[test]
    fn clean_and_explicit_versions_do_not_share_a_text_mapping() {
        let mut track = wanted("Song", "Artist", 180_000);
        track.explicit = Some(true);
        let explicit = keys_of(&track);
        track.explicit = Some(false);
        assert_ne!(keys_of(&track), explicit);
    }

    #[test]
    fn keys_use_the_isrc_and_a_normalized_text_key() {
        let mut track = wanted("Beyonc\u{e9}'s Song", "BEYONC\u{c9}", 261_400);
        let plain = keys_of(&track);
        assert_eq!(plain.len(), 1);
        assert!(plain[0].starts_with("t:beyonces song"));
        assert!(plain[0].ends_with("|261"));
        track.isrc = Some("usrc17607839".into());
        let keys = keys_of(&track);
        assert_eq!(keys[0], "isrc:USRC17607839");
        assert_eq!(keys.len(), 2);
    }
}
