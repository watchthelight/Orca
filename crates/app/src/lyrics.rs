// <wtl> project: orca | file: crates/app/src/lyrics.rs | author: watchthelight </wtl>
//! Synced lyrics from lrclib.net (docs/decisions/0029-synced-lyrics-from-lrclib.md).
//!
//! Off until the listener turns it on, and while it is off nothing is asked of anyone: the Pod's
//! views are looked at for nothing. While it is on, each time the Pod's current track changes
//! this copy asks lrclib.net for that track's lyrics, by title, first artist, album and length,
//! on the shell's runtime and never on a window's thread. Every member of a Pod does this for
//! themselves and follows the Pod's own position, so nothing about lyrics goes over the Pod's
//! connection and an older Orca in the same Pod is not affected.
//!
//! What comes back is kept in memory only, for the run, and is dropped when the switch goes off.
//! Lyrics with no timing, an instrumental, a track the service does not have, and an answer that
//! did not come all end the same way: nothing is shown.
//!
//! The service asks for a User-Agent that names the program and a page for it (the program's
//! name, its version and the project's address, nothing of the listener), one request at a time,
//! and that a `Retry-After` is waited out. All three are done here.

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use orca_engine::PodView;
pub use orca_lyrics::Lines;
use orca_lyrics::{Query, lrclib};
use serde::Serialize;
use tokio::runtime::Handle;

/// What the service is told this program is: its name and version and where the project is.
pub const AGENT: &str =
    concat!("Orca/", env!("CARGO_PKG_VERSION"), " (https://github.com/watchthelight/Orca)");

/// How many tracks are kept.
const KEEP: usize = 64;
/// How long a track the service does not have is not asked for again: it may be added.
const MISSING_FOR: Duration = Duration::from_secs(10 * 60);
/// How long a failed lookup is not asked for again.
const FAILED_FOR: Duration = Duration::from_secs(60);
/// The longest a `Retry-After` is waited out.
const MAX_WAIT: u64 = 300;
/// Between a request and the next one of one lookup (the service asks for 200 to 500 ms).
const BETWEEN: Duration = Duration::from_millis(300);
/// The file the switch is kept in, in the data folder.
const FILE: &str = "lyrics.json";

/// What the service answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
    /// Seconds the service asked to wait, when it did.
    pub retry_after: Option<u64>,
}

/// How a request is made. The shell's is [`Http`]; the tests have their own.
pub trait Fetch: Send + Sync {
    /// `GET`s the address.
    fn get<'a>(
        &'a self,
        url: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Reply, String>> + Send + 'a>>;
}

/// Orca's HTTP client for the service: https only, no redirect, no proxy, a time limit, the
/// User-Agent above. Built when the first request is made, so a copy that never has the
/// lyrics on never builds it.
#[derive(Debug, Default)]
pub struct Http {
    client: OnceLock<Result<reqwest::Client, String>>,
}

/// The most an answer may hold, in bytes.
const MAX_BODY: usize = 2 * 1024 * 1024;

impl Http {
    fn client(&self) -> Result<&reqwest::Client, String> {
        self.client
            .get_or_init(|| {
                static ONCE: std::sync::Once = std::sync::Once::new();
                ONCE.call_once(|| {
                    // The ring provider, to match the rest of Orca (see webcontrol.rs).
                    #[allow(deprecated)]
                    let provider = rustls::crypto::ring::default_provider();
                    let _ = provider.install_default();
                });
                reqwest::Client::builder()
                    .user_agent(AGENT)
                    .https_only(true)
                    .connect_timeout(Duration::from_secs(8))
                    .timeout(Duration::from_secs(15))
                    .redirect(reqwest::redirect::Policy::none())
                    .no_proxy()
                    .build()
                    .map_err(|e| format!("could not make a client: {e}"))
            })
            .as_ref()
            .map_err(Clone::clone)
    }
}

impl Fetch for Http {
    fn get<'a>(
        &'a self,
        url: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Reply, String>> + Send + 'a>> {
        Box::pin(async move {
            let mut answer =
                self.client()?.get(url).send().await.map_err(|_| "no answer".to_owned())?;
            let status = answer.status().as_u16();
            let retry_after = answer
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse().ok());
            if answer.content_length().is_some_and(|length| length > MAX_BODY as u64) {
                return Err("answer too large".to_owned());
            }
            let mut body = Vec::new();
            while let Some(chunk) = answer.chunk().await.map_err(|_| "no answer".to_owned())? {
                if body.len() + chunk.len() > MAX_BODY {
                    return Err("answer too large".to_owned());
                }
                body.extend_from_slice(&chunk);
            }
            Ok(Reply { status, body: String::from_utf8_lossy(&body).into_owned(), retry_after })
        })
    }
}

/// What the lyrics panel shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "shown", rename_all = "snake_case")]
pub enum Shown {
    /// The listener has not turned lyrics on.
    Off,
    /// On, and no track the service can be asked about.
    Idle,
    /// Asked, no answer yet.
    Loading,
    /// The service has no synced lyrics for it, or did not answer. The panel shows nothing.
    NotFound,
    Found {
        lines: Arc<Lines>,
    },
}

/// What the front end is told when it changes (`Event::Lyrics`, `lyrics` on the page).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Update {
    pub on: bool,
    /// Which track it is for, so that a late answer is not drawn over another track.
    pub track: Option<String>,
    #[serde(flatten)]
    pub shown: Shown,
}

#[derive(Debug, Clone)]
enum Kept {
    Found(Arc<Lines>),
    Missing,
}

#[derive(Debug)]
struct Entry {
    kept: Kept,
    at: Instant,
    ttl: Option<Duration>,
}

#[derive(Debug)]
struct State {
    /// The key of the track now asked for or shown.
    track: Option<String>,
    generation: u64,
    shown: Shown,
    cache: HashMap<String, Entry>,
    /// No request before this, because the service said to wait.
    wait_until: Option<Instant>,
    /// Where the switch is kept.
    store: Option<PathBuf>,
}

struct Inner {
    fetch: Arc<dyn Fetch>,
    sink: Box<dyn Fn(Update) + Send + Sync>,
    on: AtomicBool,
    state: Mutex<State>,
    /// One lookup at a time, as the service asks.
    one_at_a_time: tokio::sync::Mutex<()>,
    between: Duration,
}

/// The lyrics of the Pod's current track. Cheap to clone: every copy is the same one.
#[derive(Clone)]
pub struct Lyrics(Arc<Inner>);

impl std::fmt::Debug for Lyrics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lyrics").field("on", &self.is_on()).finish_non_exhaustive()
    }
}

impl Lyrics {
    /// Lyrics that are off, asking through `fetch` and telling `sink` of every change.
    pub fn new(fetch: Arc<dyn Fetch>, sink: impl Fn(Update) + Send + Sync + 'static) -> Self {
        Self::with_delay(fetch, sink, BETWEEN)
    }

    fn with_delay(
        fetch: Arc<dyn Fetch>,
        sink: impl Fn(Update) + Send + Sync + 'static,
        between: Duration,
    ) -> Self {
        Self(Arc::new(Inner {
            fetch,
            sink: Box::new(sink),
            on: AtomicBool::new(false),
            state: Mutex::new(State {
                track: None,
                generation: 0,
                shown: Shown::Off,
                cache: HashMap::new(),
                wait_until: None,
                store: None,
            }),
            one_at_a_time: tokio::sync::Mutex::new(()),
            between,
        }))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_on(&self) -> bool {
        self.0.on.load(Ordering::SeqCst)
    }

    /// What is shown now.
    pub fn update(&self) -> Update {
        let state = self.state();
        Update { on: self.is_on(), track: state.track.clone(), shown: state.shown.clone() }
    }

    fn tell(&self, update: Update) {
        (self.0.sink)(update);
    }

    /// Reads the kept switch from this folder, and keeps it there from now on. Sends nothing.
    pub fn open(&self, folder: PathBuf) {
        let file = folder.join(FILE);
        let on = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|value| value.get("on")?.as_bool())
            .unwrap_or(false);
        let mut state = self.state();
        state.store = Some(file);
        if on {
            self.0.on.store(true, Ordering::SeqCst);
            state.shown = Shown::Idle;
        }
    }

    fn keep_switch(&self, state: &State, on: bool) {
        let Some(file) = &state.store else { return };
        let part = file.with_extension("part");
        let written = std::fs::write(&part, format!("{{\"on\":{on}}}\n"))
            .and_then(|()| std::fs::rename(&part, file));
        if let Err(error) = written {
            let _ = std::fs::remove_file(&part);
            log::warn!(target: "orca::lyrics", "the switch was not kept: {error}");
        }
    }

    /// Turns the lyrics on or off. Off drops everything held and stops any lookup before its
    /// next request. On looks at `view` now, if there is a Pod.
    pub fn set_on(&self, on: bool, view: Option<&PodView>, runtime: &Handle) {
        {
            let mut state = self.state();
            if self.0.on.swap(on, Ordering::SeqCst) == on {
                return;
            }
            self.keep_switch(&state, on);
            state.track = None;
            state.cache.clear();
            state.generation += 1;
            state.shown = if on { Shown::Idle } else { Shown::Off };
        }
        self.tell(self.update());
        if on && let Some(view) = view {
            self.on_view(view, runtime);
        }
    }

    /// The Pod changed. When the lyrics are on and the current track is another one, asks for
    /// its lyrics. A view in which the track is the same does nothing at all.
    pub fn on_view(&self, view: &PodView, runtime: &Handle) {
        if !self.is_on() {
            return;
        }
        let query = view.state.queue.current.as_ref().and_then(|item| {
            let track = &item.track;
            Query::new(&track.title, &track.artists, track.album.as_deref(), track.duration_ms)
        });
        self.on_track(query, runtime);
    }

    /// The Pod's current track is this one, or none that the service can be asked about.
    pub fn on_track(&self, query: Option<Query>, runtime: &Handle) {
        if !self.is_on() {
            return;
        }
        let key = query.as_ref().map(Query::key);
        let update = {
            let mut state = self.state();
            if !self.is_on() || state.track == key {
                return;
            }
            state.generation += 1;
            let generation = state.generation;
            state.track.clone_from(&key);
            let (Some(query), Some(key)) = (query, key.as_ref()) else {
                state.shown = Shown::Idle;
                return self.tell_from(state);
            };
            let hit = state.cache.get(key).filter(|e| e.ttl.is_none_or(|ttl| e.at.elapsed() < ttl));
            match hit.map(|entry| entry.kept.clone()) {
                Some(Kept::Found(lines)) => state.shown = Shown::Found { lines },
                Some(Kept::Missing) => state.shown = Shown::NotFound,
                None => {
                    state.shown = Shown::Loading;
                    let lyrics = self.clone();
                    let key = key.clone();
                    runtime.spawn(async move { lyrics.look_up(query, key, generation).await });
                }
            }
            Update { on: true, track: state.track.clone(), shown: state.shown.clone() }
        };
        self.tell(update);
    }

    fn tell_from(&self, state: std::sync::MutexGuard<'_, State>) {
        let update =
            Update { on: self.is_on(), track: state.track.clone(), shown: state.shown.clone() };
        drop(state);
        self.tell(update);
    }

    /// Whether this lookup is still wanted and the lyrics are still on: checked before
    /// every request, so a lookup that was overtaken or switched off sends nothing more.
    fn wanted(&self, generation: u64) -> bool {
        self.state().generation == generation && self.is_on()
    }

    /// How long to wait before a request may go out, if the service asked to wait.
    fn must_wait(&self) -> Option<Duration> {
        let until = self.state().wait_until?;
        until.checked_duration_since(Instant::now())
    }

    /// One request. `None` when it was not sent or not answered, which ends the lookup.
    async fn ask(&self, generation: u64, url: &str) -> Option<Reply> {
        if !self.wanted(generation) || self.must_wait().is_some() {
            return None;
        }
        let reply = self.0.fetch.get(url).await.ok()?;
        if matches!(reply.status, 429 | 503) {
            let wait = reply.retry_after.unwrap_or(60).min(MAX_WAIT);
            self.state().wait_until = Some(Instant::now() + Duration::from_secs(wait));
            return None;
        }
        Some(reply)
    }

    /// The lookup: `GET /api/get`, then `GET /api/search` when that found no usable record.
    async fn look_up(&self, query: Query, key: String, generation: u64) {
        let _turn = self.0.one_at_a_time.lock().await;
        // `Err` is a lookup that did not finish: it is not held for as long as an answer.
        let found: Result<Option<Lines>, ()> = async {
            let get = lrclib::url("/api/get", &query.get_params());
            let reply = self.ask(generation, &get).await.ok_or(())?;
            match reply.status {
                200 => {
                    if let Some(record) = lrclib::read_record(&reply.body) {
                        if let Some(lines) = lrclib::from_record(&record, &query) {
                            return Ok(Some(lines));
                        }
                        if lrclib::is_instrumental(&record, &query) {
                            return Ok(None);
                        }
                    }
                }
                404 => {}
                _ => return Err(()),
            }
            tokio::time::sleep(self.0.between).await;
            let search = lrclib::url("/api/search", &query.search_params());
            let reply = self.ask(generation, &search).await.ok_or(())?;
            if reply.status != 200 {
                return Err(());
            }
            Ok(lrclib::from_list(&lrclib::read_list(&reply.body), &query))
        }
        .await;
        let (shown, entry) = match found {
            Ok(Some(lines)) => {
                let lines = Arc::new(lines);
                (
                    Shown::Found { lines: Arc::clone(&lines) },
                    Some(Entry { kept: Kept::Found(lines), at: Instant::now(), ttl: None }),
                )
            }
            Ok(None) => (
                Shown::NotFound,
                Some(Entry { kept: Kept::Missing, at: Instant::now(), ttl: Some(MISSING_FOR) }),
            ),
            Err(()) => (
                Shown::NotFound,
                Some(Entry { kept: Kept::Missing, at: Instant::now(), ttl: Some(FAILED_FOR) }),
            ),
        };
        let update = {
            let mut state = self.state();
            // Off, or another track by now: the answer is dropped, and nothing is kept.
            if !self.is_on() || state.generation != generation {
                return;
            }
            if let Some(entry) = entry {
                if state.cache.len() >= KEEP
                    && let Some(oldest) =
                        state.cache.iter().min_by_key(|(_, e)| e.at).map(|(k, _)| k.clone())
                {
                    state.cache.remove(&oldest);
                }
                state.cache.insert(key, entry);
            }
            state.shown = shown;
            Update { on: true, track: state.track.clone(), shown: state.shown.clone() }
        };
        self.tell(update);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A service that answers from a table and counts the requests it was sent.
    #[derive(Default)]
    struct Stand {
        asked: Mutex<Vec<String>>,
        get: Mutex<Option<Reply>>,
        search: Mutex<Option<Reply>>,
    }

    fn reply(status: u16, body: &str) -> Reply {
        Reply { status, body: body.to_owned(), retry_after: None }
    }

    impl Fetch for Stand {
        fn get<'a>(
            &'a self,
            url: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<Reply, String>> + Send + 'a>> {
            Box::pin(async move {
                self.asked.lock().unwrap_or_else(PoisonError::into_inner).push(url.to_owned());
                let table = if url.contains("/api/get") { &self.get } else { &self.search };
                table
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone()
                    .ok_or_else(|| "no answer".to_owned())
            })
        }
    }

    impl Stand {
        fn count(&self) -> usize {
            self.asked.lock().unwrap_or_else(PoisonError::into_inner).len()
        }
    }

    const SONG: &str = r#"{"trackName":"Twinklestar","artistName":"Someone","duration":200,
        "instrumental":false,"syncedLyrics":"[00:01.00] one\n[00:02.00] two"}"#;

    fn track(title: &str) -> Option<Query> {
        Query::new(title, &["Someone".to_owned()], None, 200_000)
    }

    fn lyrics(stand: &Arc<Stand>) -> (Lyrics, Arc<Mutex<Vec<Update>>>) {
        let told = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&told);
        let lyrics = Lyrics::with_delay(
            Arc::clone(stand) as Arc<dyn Fetch>,
            move |update| sink.lock().unwrap_or_else(PoisonError::into_inner).push(update),
            Duration::ZERO,
        );
        (lyrics, told)
    }

    async fn settle(lyrics: &Lyrics) {
        for _ in 0..200 {
            if !matches!(lyrics.update().shown, Shown::Loading) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    #[tokio::test]
    async fn returning_to_the_same_track_retires_the_first_request() {
        let stand = Arc::new(Stand::default());
        let (lyrics, _) = lyrics(&stand);
        let runtime = Handle::current();
        lyrics.set_on(true, None, &runtime);
        lyrics.on_track(track("First"), &runtime);
        let first = lyrics.state().generation;
        lyrics.on_track(track("Second"), &runtime);
        lyrics.on_track(track("First"), &runtime);
        assert!(!lyrics.wanted(first));
    }

    #[tokio::test]
    async fn off_sends_nothing_however_many_views_come() {
        let stand = Arc::new(Stand::default());
        let (lyrics, told) = lyrics(&stand);
        for title in ["Twinklestar", "Another", "Twinklestar"] {
            lyrics.on_track(track(title), &Handle::current());
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert_eq!(stand.count(), 0);
        assert!(told.lock().unwrap_or_else(PoisonError::into_inner).is_empty());
        assert_eq!(lyrics.update().shown, Shown::Off);
    }

    #[tokio::test]
    async fn on_asks_once_per_track_and_shows_what_came() {
        let stand = Arc::new(Stand::default());
        *stand.get.lock().unwrap_or_else(PoisonError::into_inner) = Some(reply(200, SONG));
        let (lyrics, told) = lyrics(&stand);
        lyrics.set_on(true, None, &Handle::current());
        lyrics.on_track(track("Twinklestar"), &Handle::current());
        assert_eq!(lyrics.update().shown, Shown::Loading);
        settle(&lyrics).await;
        let Shown::Found { lines } = lyrics.update().shown else { panic!("no lines") };
        assert_eq!(lines.len(), 2);
        // The same track again, a second later: nothing is asked.
        lyrics.on_track(track("Twinklestar"), &Handle::current());
        assert_eq!(stand.count(), 1);
        // Another track and back: the first is kept in memory and not asked for again.
        lyrics.on_track(track("Gone"), &Handle::current());
        settle(&lyrics).await;
        let before = stand.count();
        lyrics.on_track(track("Twinklestar"), &Handle::current());
        assert_eq!(stand.count(), before);
        assert!(matches!(lyrics.update().shown, Shown::Found { .. }));
        let shown: Vec<_> = told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|u| std::mem::discriminant(&u.shown))
            .collect();
        assert!(shown.len() >= 4);
    }

    #[tokio::test]
    async fn a_missing_record_falls_back_to_the_search() {
        let stand = Arc::new(Stand::default());
        *stand.get.lock().unwrap_or_else(PoisonError::into_inner) = Some(reply(404, "{}"));
        *stand.search.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(reply(200, &format!("[{SONG}]")));
        let (lyrics, _) = lyrics(&stand);
        lyrics.set_on(true, None, &Handle::current());
        lyrics.on_track(track("Twinklestar"), &Handle::current());
        settle(&lyrics).await;
        assert!(matches!(lyrics.update().shown, Shown::Found { .. }));
        let asked = stand.asked.lock().unwrap_or_else(PoisonError::into_inner).clone();
        assert_eq!(asked.len(), 2);
        assert!(asked[0].starts_with("https://lrclib.net/api/get?track_name=Twinklestar"));
        assert!(asked[0].contains("artist_name=Someone") && asked[0].contains("duration=200"));
        assert!(asked[1].starts_with("https://lrclib.net/api/search?track_name=Twinklestar"));
    }

    #[tokio::test]
    async fn plain_lyrics_nothing_found_and_no_answer_all_show_nothing() {
        let plain = r#"{"trackName":"Twinklestar","artistName":"Someone","duration":200,
            "instrumental":false,"plainLyrics":"words","syncedLyrics":null}"#;
        for (get, search) in [
            (Some(reply(200, plain)), Some(reply(200, "[]"))),
            (Some(reply(404, "{}")), Some(reply(200, "[]"))),
            (Some(reply(500, "")), None),
            (None, None),
        ] {
            let stand = Arc::new(Stand::default());
            *stand.get.lock().unwrap_or_else(PoisonError::into_inner) = get;
            *stand.search.lock().unwrap_or_else(PoisonError::into_inner) = search;
            let (lyrics, _) = lyrics(&stand);
            lyrics.set_on(true, None, &Handle::current());
            lyrics.on_track(track("Twinklestar"), &Handle::current());
            settle(&lyrics).await;
            assert_eq!(lyrics.update().shown, Shown::NotFound);
        }
    }

    #[tokio::test]
    async fn an_instrumental_ends_the_lookup_without_a_search() {
        let stand = Arc::new(Stand::default());
        let instrumental = r#"{"trackName":"Twinklestar","artistName":"Someone","duration":200,
            "instrumental":true,"syncedLyrics":null}"#;
        *stand.get.lock().unwrap_or_else(PoisonError::into_inner) = Some(reply(200, instrumental));
        let (lyrics, _) = lyrics(&stand);
        lyrics.set_on(true, None, &Handle::current());
        lyrics.on_track(track("Twinklestar"), &Handle::current());
        settle(&lyrics).await;
        assert_eq!(lyrics.update().shown, Shown::NotFound);
        assert_eq!(stand.count(), 1);
    }

    #[tokio::test]
    async fn turning_off_between_the_requests_sends_no_second_one_and_drops_everything() {
        let stand = Arc::new(Stand::default());
        *stand.get.lock().unwrap_or_else(PoisonError::into_inner) = Some(reply(404, "{}"));
        *stand.search.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(reply(200, &format!("[{SONG}]")));
        let told = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&told);
        // A pause between the two requests gives the switch time to go off.
        let lyrics = Lyrics::with_delay(
            Arc::clone(&stand) as Arc<dyn Fetch>,
            move |update| sink.lock().unwrap_or_else(PoisonError::into_inner).push(update),
            Duration::from_millis(150),
        );
        lyrics.set_on(true, None, &Handle::current());
        lyrics.on_track(track("Twinklestar"), &Handle::current());
        tokio::time::sleep(Duration::from_millis(40)).await;
        lyrics.set_on(false, None, &Handle::current());
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(stand.count(), 1);
        assert_eq!(lyrics.update().shown, Shown::Off);
        assert!(lyrics.state().cache.is_empty());
        assert_eq!(
            told.lock().unwrap_or_else(PoisonError::into_inner).last().map(|u| u.on),
            Some(false)
        );
    }

    #[tokio::test]
    async fn the_service_asking_to_wait_is_waited_for() {
        let stand = Arc::new(Stand::default());
        *stand.get.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(Reply { status: 429, body: String::new(), retry_after: Some(30) });
        let (lyrics, _) = lyrics(&stand);
        lyrics.set_on(true, None, &Handle::current());
        lyrics.on_track(track("Twinklestar"), &Handle::current());
        settle(&lyrics).await;
        assert_eq!(lyrics.update().shown, Shown::NotFound);
        assert_eq!(stand.count(), 1);
        lyrics.set_on(false, None, &Handle::current());
        lyrics.set_on(true, None, &Handle::current());
        // Another track while the wait lasts: nothing is sent.
        lyrics.on_track(track("Another"), &Handle::current());
        settle(&lyrics).await;
        assert_eq!(stand.count(), 1);
    }

    #[tokio::test]
    async fn a_track_the_service_cannot_be_asked_about_asks_nothing() {
        let stand = Arc::new(Stand::default());
        let (lyrics, _) = lyrics(&stand);
        lyrics.set_on(true, None, &Handle::current());
        lyrics.on_track(None, &Handle::current());
        lyrics.on_track(track("   "), &Handle::current());
        assert_eq!(lyrics.update().shown, Shown::Idle);
        assert_eq!(stand.count(), 0);
    }

    #[test]
    fn the_switch_is_kept_in_the_data_folder_and_is_off_without_it() {
        let folder = std::env::temp_dir().join(format!("orca-lyrics-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let runtime = tokio::runtime::Builder::new_current_thread().build().expect("runtime");
        let make = || Lyrics::new(Arc::new(Stand::default()), |_| {});
        let first = make();
        first.open(folder.clone());
        assert!(!first.is_on());
        first.set_on(true, None, runtime.handle());
        let second = make();
        second.open(folder.clone());
        assert!(second.is_on());
        // Opening sends and tells nothing: the switch is only read.
        second.set_on(false, None, runtime.handle());
        let third = make();
        third.open(folder.clone());
        assert!(!third.is_on());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A real lookup at lrclib.net through Orca's own client and lookup code. Needs the
    /// network, so it is ignored: `cargo test -p orca-app lyrics::tests::live -- --ignored`.
    #[tokio::test]
    #[ignore = "asks lrclib.net"]
    async fn live_lookup_of_a_well_known_song_has_synced_lines_and_the_right_one_at_60_s() {
        let told = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&told);
        let lyrics = Lyrics::new(Arc::new(Http::default()), move |update| {
            sink.lock().unwrap_or_else(PoisonError::into_inner).push(update);
        });
        lyrics.set_on(true, None, &Handle::current());
        let query = Query::new(
            "Never Gonna Give You Up",
            &["Rick Astley".to_owned()],
            Some("Whenever You Need Somebody"),
            213_000,
        );
        lyrics.on_track(query, &Handle::current());
        for _ in 0..400 {
            if !matches!(lyrics.update().shown, Shown::Loading) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let Shown::Found { lines } = lyrics.update().shown else {
            panic!("no synced lyrics: {:?}", lyrics.update().shown);
        };
        assert!(lines.len() > 20, "only {} lines", lines.len());
        let at = lines.current(60_000).expect("a line at 60 s");
        let line = &lines.as_slice()[at];
        println!("{} lines; at 60 s: [{} ms] {:?}", lines.len(), line.at_ms, line.text);
        assert!(line.at_ms <= 60_000 && at + 1 < lines.len());
        assert!(lines.as_slice()[at + 1].at_ms > 60_000);
        assert!(!line.text.is_empty());
    }

    #[test]
    fn the_user_agent_names_orca_and_its_repository_and_nothing_of_the_listener() {
        assert!(AGENT.starts_with("Orca/"));
        assert!(AGENT.ends_with("(https://github.com/watchthelight/Orca)"));
        assert!(AGENT.is_ascii());
    }
}
