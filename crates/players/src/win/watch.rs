// <wtl> project: orca | file: crates/players/src/win/watch.rs | author: watchthelight </wtl>
//! Watches a player's media session and publishes what it sees.
//!
//! Changes arrive as events from the system media controls. A slow poll is the safety net for an
//! event that never comes. A track change is only published once the player has put its pieces in
//! order: Spotify updates the duration before the title, and TIDAL publishes a blank title for a
//! moment.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use orca_protocol::{Capability, PlayerState, ProviderKind};
use tokio::sync::{Notify, oneshot, watch};
use tokio::time::{Instant, sleep};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::core::RuntimeType;

use super::owns_session;
use super::player::{StartLevel, WinConfig};
use crate::types::{Observation, ObservedTrack, Position};

/// Wakes the watcher, and counts what woke it.
#[derive(Debug, Default)]
pub(super) struct Wake {
    pub notify: Notify,
    pub sessions_dirty: AtomicBool,
    pub sessions: AtomicU64,
    /// Changes only when this player's media session is replaced.
    pub session_generation: AtomicU64,
    pub media: AtomicU64,
    pub playback: AtomicU64,
    pub timeline: AtomicU64,
    pub passes: AtomicU64,
    /// Loads that went through the player's own page.
    pub page_loads: AtomicU64,
    /// Why the page last could not load a track, when it was open and still could not.
    pub page_miss: Mutex<Option<String>>,
    /// Whether the player's own page could be reached when it was last asked.
    pub page: PageGate,
    /// Presses of play, pause, seek and volume that went through the player's own page.
    pub page_presses: AtomicU64,
    /// The level the listener last chose through Orca in the Windows mixer, for a player that
    /// runs without its page. TIDAL writes its own level into the mixer whenever it loads a
    /// track, and this one is put back after a load.
    pub volume: Mutex<Option<f32>>,
}

/// How long a page that could not be reached is left alone before it is asked again. A player
/// started without its debugging port refuses the connection at once, but a press should not
/// pay even that each time.
pub(super) const PAGE_RETRY_MS: u64 = 15_000;

/// Milliseconds on a clock that only moves forward, counted from the first look at it.
pub(super) fn now_ms() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    u64::try_from(START.get_or_init(std::time::Instant::now).elapsed().as_millis())
        .unwrap_or(u64::MAX)
}

/// Remembers that the player's page could not be reached, and for how long that holds.
/// Only a refused connection counts: a page that was slow or said no to one press is asked
/// again at the next.
#[derive(Debug, Default)]
pub(super) struct PageGate {
    /// When the page was last found closed, in `now_ms`, or 0 while it is not.
    closed_at: AtomicU64,
}

impl PageGate {
    /// Whether a press at `now` goes straight to the Windows routes.
    pub fn closed(&self, now: u64) -> bool {
        let at = self.closed_at.load(Ordering::Relaxed);
        at != 0 && now.saturating_sub(at) < PAGE_RETRY_MS
    }

    pub fn close(&self, now: u64) {
        self.closed_at.store(now.max(1), Ordering::Relaxed);
    }

    pub fn open(&self) {
        self.closed_at.store(0, Ordering::Relaxed);
    }
}

/// What the player object and the watcher share.
pub(super) struct Shared {
    pub provider: ProviderKind,
    pub config: WinConfig,
    pub tx: watch::Sender<Observation>,
    pub session: Mutex<Option<Session>>,
    pub caps: Mutex<Vec<Capability>>,
    pub wake: Arc<Wake>,
    /// The track the player's own page loaded last, when the page named its length.
    pub page_track: Mutex<Option<PageTrack>>,
    /// After a load: the mixer level the track must start at. The next play holds the player
    /// muted until it plays at that level (`WinMediaPlayer::play`).
    pub start_level: Mutex<Option<StartLevel>>,
}

/// A track that the player's own page loaded, with the length the page named. TIDAL leaves the
/// length of the track before in the media controls until the new one plays, and the length it
/// shows then can differ from the page's by a little. A load answers with the page's length, so
/// every publication of that track has to carry the same one: the track is told apart from
/// others by title, artists and length.
///
/// Spotify names no length in its page, and shows two of its own: a track that its page loaded
/// paused has one length in the media controls, and one millisecond more once it plays
/// (measured on 2026-12-13: 208562, then 208563). The Pod took the second for another track and
/// went on to the next one. The length the track landed with is kept for it in the same way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PageTrack {
    pub title: String,
    pub artists: Vec<String>,
    /// The length the media controls showed when the track landed.
    pub shown_ms: u32,
    /// The length the page named.
    pub ms: u32,
    /// The position and its stamp that the media controls held when the track landed. TIDAL
    /// publishes no position for a track that has not played yet, so this is where the track
    /// before stood, and it stays until some time into the new one. It says nothing about this
    /// track and is not passed on. Not noted yet when `None`.
    pub old_position: Option<Option<(u32, i64)>>,
}

impl PageTrack {
    /// For a page that named no length: the track keeps the length it landed with. Its position
    /// is its own and is passed on.
    pub fn as_shown(landed: &ObservedTrack) -> Self {
        Self {
            title: landed.title.clone(),
            artists: landed.artists.clone(),
            shown_ms: landed.duration_ms,
            ms: landed.duration_ms,
            old_position: Some(None),
        }
    }

    fn is(&self, track: &ObservedTrack) -> bool {
        track.title == self.title && track.artists == self.artists
    }

    /// Gives the track the page's length, if it is this track.
    fn settle(&self, track: &mut ObservedTrack, tolerance_ms: u32) {
        if !self.is(track) {
            return;
        }
        let near = track.duration_ms.abs_diff(self.ms) <= tolerance_ms;
        if near || track.duration_ms == self.shown_ms {
            track.duration_ms = self.ms;
        }
    }
}

impl Shared {
    pub fn session(&self) -> Option<Session> {
        lock(&self.session).clone()
    }

    /// A new media session can have a different slider, track and page.
    /// Keep the listener's explicit mixer choice, but forget the old load.
    fn new_session(&self) {
        self.wake.session_generation.fetch_add(1, Ordering::Relaxed);
        self.wake.page.open();
        *lock(&self.page_track) = None;
        *lock(&self.start_level) = None;
    }

    /// Notes or forgets the track the page loaded, and corrects what is published already.
    pub fn set_page_track(&self, page: Option<PageTrack>) {
        *lock(&self.page_track) = page.clone();
        let Some(page) = page else { return };
        let tolerance = self.config.duration_tolerance_ms;
        self.tx.send_if_modified(|observation| {
            let Some(track) = observation.track.as_mut().filter(|track| page.is(track)) else {
                return false;
            };
            // What is published now was read before the page's answer: the length and the
            // position are the ones the track before left.
            page.settle(track, tolerance);
            observation.position = None;
            observation.changed += 1;
            true
        });
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---------------------------------------------------------------------------------------------
// Pure parts
// ---------------------------------------------------------------------------------------------

/// 100 ns ticks between 1601-01-01, where Windows dates start, and 1970-01-01.
const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

pub(super) fn now_ticks() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_nanos() / 100).unwrap_or(0) + UNIX_EPOCH_TICKS)
}

/// How long ago the player stamped its timeline. `None` when it never did. A stamp in the
/// future (clock differences of a few milliseconds) counts as now.
pub(super) fn age_of(updated_ticks: i64, now_ticks: i64) -> Option<Duration> {
    if updated_ticks <= 0 {
        return None;
    }
    let ticks = u64::try_from(now_ticks.saturating_sub(updated_ticks)).unwrap_or(0);
    Some(Duration::from_nanos(ticks.saturating_mul(100)))
}

fn ticks_to_ms(ticks: i64) -> u32 {
    u32::try_from((ticks / 10_000).max(0)).unwrap_or(u32::MAX)
}

/// Decides when a track is consistent enough to publish.
#[derive(Debug)]
pub(super) struct Settle {
    published: Option<ObservedTrack>,
    candidate: Option<(ObservedTrack, Instant)>,
    ever: bool,
    settle: Duration,
    inconsistent: Duration,
}

impl Settle {
    pub fn new(settle: Duration, inconsistent: Duration) -> Self {
        Self { published: None, candidate: None, ever: false, settle, inconsistent }
    }

    /// Whether a different track is waiting to be published.
    pub fn pending(&self) -> bool {
        self.candidate.is_some()
    }

    /// Takes what the player shows now (`None` when it is incomplete: no title, no length).
    /// Returns the track to publish, and when to look again if one is still settling.
    ///
    /// A track that differs from the published one has to be seen unchanged for `settle`. When
    /// only the length differs, the title has most likely not caught up yet (Spotify), and the
    /// wait is `inconsistent`. The first complete track after the start is taken at once.
    pub fn step(
        &mut self,
        seen: Option<ObservedTrack>,
        now: Instant,
    ) -> (Option<ObservedTrack>, Option<Duration>) {
        let Some(key) = seen else {
            self.candidate = None;
            return (None, None);
        };
        if self.published.as_ref() == Some(&key) {
            self.candidate = None;
            return (Some(key), None);
        }
        if self.ever {
            let need = match &self.published {
                Some(old) if old.title == key.title && old.duration_ms != key.duration_ms => {
                    self.inconsistent
                }
                _ => self.settle,
            };
            match &self.candidate {
                Some((candidate, since)) if *candidate == key => {
                    let waited = now.saturating_duration_since(*since);
                    if waited < need {
                        return (None, Some(need - waited));
                    }
                }
                _ => {
                    self.candidate = Some((key, now));
                    return (None, Some(need));
                }
            }
        }
        self.published = Some(key.clone());
        self.candidate = None;
        self.ever = true;
        (Some(key), None)
    }
}

fn player_state(status: Status, has_track: bool, pending: bool) -> PlayerState {
    if has_track {
        return match status {
            Status::Playing => PlayerState::Playing,
            Status::Changing => PlayerState::Loading,
            _ => PlayerState::Paused,
        };
    }
    match status {
        Status::Playing | Status::Changing => PlayerState::Loading,
        _ if pending => PlayerState::Loading,
        _ => PlayerState::Idle,
    }
}

// ---------------------------------------------------------------------------------------------
// Reading the session
// ---------------------------------------------------------------------------------------------

struct Raw {
    status: Status,
    title: String,
    artist: String,
    album: String,
    has_thumbnail: bool,
    position_ms: u32,
    duration_ms: u32,
    updated_ticks: i64,
    can_seek: bool,
    can_next: bool,
    can_previous: bool,
}

impl Raw {
    fn track(&self) -> Option<ObservedTrack> {
        if self.title.trim().is_empty() || self.duration_ms == 0 {
            return None;
        }
        Some(ObservedTrack {
            title: self.title.clone(),
            artists: if self.artist.trim().is_empty() {
                Vec::new()
            } else {
                vec![self.artist.clone()]
            },
            album: (!self.album.trim().is_empty()).then(|| self.album.clone()),
            duration_ms: self.duration_ms,
        })
    }
}

async fn read(session: &Session) -> windows::core::Result<Raw> {
    let info = session.GetPlaybackInfo()?;
    let status = info.PlaybackStatus()?;
    let controls = info.Controls()?;
    let timeline = session.GetTimelineProperties()?;
    let start = timeline.StartTime()?.Duration;
    let end = timeline.EndTime()?.Duration;
    let position = timeline.Position()?.Duration;
    let props = session.TryGetMediaPropertiesAsync()?.await?;
    Ok(Raw {
        status,
        title: props.Title()?.to_string(),
        artist: props.Artist()?.to_string(),
        album: props.AlbumTitle()?.to_string(),
        has_thumbnail: props.Thumbnail().is_ok(),
        position_ms: ticks_to_ms(position - start),
        duration_ms: ticks_to_ms(end - start),
        updated_ticks: timeline.LastUpdatedTime()?.UniversalTime,
        can_seek: controls.IsPlaybackPositionEnabled().unwrap_or(false),
        can_next: controls.IsNextEnabled().unwrap_or(false),
        can_previous: controls.IsPreviousEnabled().unwrap_or(false),
    })
}

fn capabilities(raw: &Raw) -> Vec<Capability> {
    let mut caps = vec![
        Capability::ObserveTrack,
        Capability::Position,
        Capability::Play,
        Capability::Pause,
        Capability::LoadTrack,
        Capability::Events,
    ];
    if raw.can_seek || raw.duration_ms > 0 {
        caps.push(Capability::Seek);
    }
    if raw.can_next {
        caps.push(Capability::Next);
    }
    if raw.can_previous {
        caps.push(Capability::Previous);
    }
    if raw.has_thumbnail {
        caps.push(Capability::Artwork);
    }
    caps
}

// ---------------------------------------------------------------------------------------------
// The watcher
// ---------------------------------------------------------------------------------------------

fn handler<S, A>(wake: &Arc<Wake>, counter: fn(&Wake) -> &AtomicU64) -> TypedEventHandler<S, A>
where
    S: RuntimeType + 'static,
    A: RuntimeType + 'static,
{
    let wake = Arc::clone(wake);
    TypedEventHandler::new(move |_, _| {
        counter(&wake).fetch_add(1, Ordering::Relaxed);
        wake.notify.notify_one();
        Ok(())
    })
}

/// A session with the three event registrations that watch it.
struct Registered {
    session: Session,
    tokens: [i64; 3],
}

impl Drop for Registered {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

#[derive(PartialEq)]
struct View {
    state: PlayerState,
    track: Option<ObservedTrack>,
    position: Option<(u32, i64)>,
}

struct Watcher {
    manager: Option<(Manager, i64)>,
    registered: Option<Registered>,
    settle: Settle,
    last: Option<View>,
    failures: u32,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        if let Some((manager, token)) = &self.manager {
            let _ = manager.RemoveSessionsChanged(*token);
        }
    }
}

impl Watcher {
    fn new(config: &WinConfig) -> Self {
        Self {
            manager: None,
            registered: None,
            settle: Settle::new(config.settle, config.settle_inconsistent),
            last: None,
            failures: 0,
        }
    }

    fn publish(&mut self, shared: &Shared, mut view: View, at: Option<Instant>) {
        if let Some(track) = view.track.as_mut()
            && let Some(page) = lock(&shared.page_track).as_mut()
        {
            page.settle(track, shared.config.duration_tolerance_ms);
            if page.is(track) {
                let before = self.last.as_ref().and_then(|last| last.position);
                let old = *page.old_position.get_or_insert(before);
                if view.position == old {
                    view.position = None;
                }
            }
        }
        if self.last.as_ref() == Some(&view) {
            return;
        }
        shared.tx.send_modify(|observation| {
            observation.state = view.state;
            observation.track = view.track.clone();
            observation.position = match (view.position, at) {
                (Some((ms, _)), Some(at)) => Some(Position { ms, at }),
                _ => None,
            };
            observation.changed += 1;
        });
        self.last = Some(view);
    }

    fn publish_state(&mut self, shared: &Shared, state: PlayerState) {
        self.settle = Settle::new(shared.config.settle, shared.config.settle_inconsistent);
        self.publish(shared, View { state, track: None, position: None }, None);
    }

    /// One look at the player. Returns when to look again, if something is still settling.
    async fn pass(
        &mut self,
        shared: &Shared,
        force_lookup: bool,
    ) -> windows::core::Result<Option<Duration>> {
        shared.wake.passes.fetch_add(1, Ordering::Relaxed);
        if self.manager.is_none() {
            let manager = Manager::RequestAsync()?.await?;
            let wake = &shared.wake;
            let on_sessions = {
                let wake = Arc::clone(wake);
                TypedEventHandler::new(move |_, _| {
                    wake.sessions.fetch_add(1, Ordering::Relaxed);
                    wake.sessions_dirty.store(true, Ordering::Relaxed);
                    wake.notify.notify_one();
                    Ok(())
                })
            };
            let token = manager.SessionsChanged(&on_sessions)?;
            self.manager = Some((manager, token));
        }
        let dirty = shared.wake.sessions_dirty.swap(false, Ordering::Relaxed);
        if force_lookup || dirty || self.registered.is_none() {
            self.look_up(shared)?;
        }
        let Some(registered) = &self.registered else {
            self.publish_state(shared, PlayerState::Absent);
            lock(&shared.caps).clear();
            return Ok(None);
        };
        let session = registered.session.clone();
        let raw = match read(&session).await {
            Ok(raw) => raw,
            Err(error) => {
                // The session may have gone away between the lookup and the read.
                self.registered = None;
                *lock(&shared.session) = None;
                shared.wake.sessions_dirty.store(true, Ordering::Relaxed);
                return Err(error);
            }
        };
        let now = Instant::now();
        let (track, wait) = self.settle.step(raw.track(), now);
        let state = player_state(raw.status, track.is_some(), self.settle.pending());
        let (position, at) = match &track {
            Some(_) => {
                let age = age_of(raw.updated_ticks, now_ticks()).unwrap_or(Duration::ZERO);
                let at = now.checked_sub(age).unwrap_or(now);
                (Some((raw.position_ms, raw.updated_ticks)), Some(at))
            }
            None => (None, None),
        };
        self.publish(shared, View { state, track, position }, at);
        *lock(&shared.caps) = capabilities(&raw);
        Ok(wait)
    }

    fn look_up(&mut self, shared: &Shared) -> windows::core::Result<()> {
        let Some((manager, _)) = &self.manager else { return Ok(()) };
        let mut found = None;
        for session in manager.GetSessions()? {
            if owns_session(shared.provider, &session.SourceAppUserModelId()?.to_string()) {
                found = Some(session);
                break;
            }
        }
        match (found, &self.registered) {
            (None, _) => {
                self.registered = None;
                *lock(&shared.session) = None;
            }
            (Some(session), Some(current)) if session == current.session => {}
            (Some(session), _) => {
                let wake = &shared.wake;
                let tokens = [
                    session.MediaPropertiesChanged(&handler(wake, |w| &w.media))?,
                    session.PlaybackInfoChanged(&handler(wake, |w| &w.playback))?,
                    session.TimelinePropertiesChanged(&handler(wake, |w| &w.timeline))?,
                ];
                shared.new_session();
                *lock(&shared.session) = Some(session.clone());
                // Dropping the old registration removes its handlers.
                self.registered = Some(Registered { session, tokens });
                // A new session has a new track to settle on.
                self.settle = Settle::new(shared.config.settle, shared.config.settle_inconsistent);
                self.last = None;
            }
        }
        Ok(())
    }
}

/// The watcher task. Sends on `ready` after the first look, whatever it found.
pub(super) async fn run(shared: Arc<Shared>, ready: oneshot::Sender<()>) {
    let mut watcher = Watcher::new(&shared.config);
    let mut ready = Some(ready);
    let mut force_lookup = true;
    loop {
        let wait = match watcher.pass(&shared, force_lookup).await {
            Ok(wait) => {
                watcher.failures = 0;
                wait
            }
            Err(_) => {
                watcher.failures += 1;
                if watcher.failures >= 3 {
                    watcher.publish_state(&shared, PlayerState::Error);
                }
                Some(Duration::from_millis(500))
            }
        };
        if let Some(ready) = ready.take() {
            let _ = ready.send(());
        }
        let poll = shared.config.poll_interval;
        let sleep_for = wait.map_or(poll, |d| d.min(poll)).max(Duration::from_millis(5));
        tokio::select! {
            () = shared.wake.notify.notified() => {
                // Several events come in a burst for one change. Let them land.
                sleep(Duration::from_millis(8)).await;
                force_lookup = false;
            }
            () = sleep(sleep_for) => {
                force_lookup = wait.is_none();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_closed_page_is_left_alone_for_a_while_then_asked_again() {
        let gate = super::PageGate::default();
        assert!(!gate.closed(0));
        gate.close(1_000);
        assert!(gate.closed(1_000));
        assert!(gate.closed(1_000 + super::PAGE_RETRY_MS - 1));
        assert!(!gate.closed(1_000 + super::PAGE_RETRY_MS));
        gate.close(0);
        assert!(gate.closed(5), "a page closed at the clock's start still counts");
        gate.open();
        assert!(!gate.closed(5));
    }

    use super::*;

    #[test]
    fn tidal_restart_forgets_the_old_load_and_retries_the_page() {
        let (tx, _) = watch::channel(Observation::new(PlayerState::Absent));
        let shared = Shared {
            provider: ProviderKind::Tidal,
            config: WinConfig::default(),
            tx,
            session: Mutex::new(None),
            caps: Mutex::new(Vec::new()),
            wake: Arc::new(Wake::default()),
            page_track: Mutex::new(Some(PageTrack {
                title: "Previous".into(),
                artists: Vec::new(),
                shown_ms: 1000,
                ms: 2000,
                old_position: None,
            })),
            start_level: Mutex::new(Some(StartLevel::Settled(0.7))),
        };
        shared.wake.page.close(100);
        *lock(&shared.wake.volume) = Some(0.12);
        shared.new_session();
        assert!(!shared.wake.page.closed(110));
        assert!(lock(&shared.page_track).is_none());
        assert!(lock(&shared.start_level).is_none());
        assert_eq!(*lock(&shared.wake.volume), Some(0.12));
        assert_eq!(shared.wake.session_generation.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_track_keeps_the_length_it_landed_with_when_the_page_named_none() {
        let track = |title: &str, duration_ms| ObservedTrack {
            title: title.into(),
            artists: vec!["C418".into()],
            album: None,
            duration_ms,
        };
        // Spotify, 2026-12-13: 208562 ms while loaded and paused, 208563 ms once it played.
        let page = PageTrack::as_shown(&track("Subwoofer Lullaby", 208_562));
        let mut playing = track("Subwoofer Lullaby", 208_563);
        page.settle(&mut playing, 2_000);
        assert_eq!(playing.duration_ms, 208_562);
        let mut other = track("Living Mice", 177_500);
        page.settle(&mut other, 2_000);
        assert_eq!(other.duration_ms, 177_500);
        assert_eq!(page.old_position, Some(None));
    }

    #[test]
    fn a_page_loaded_track_keeps_the_length_the_page_named() {
        let page = PageTrack {
            title: "Sweden".into(),
            artists: vec!["C418".into()],
            shown_ms: 146_000,
            ms: 215_500,
            old_position: None,
        };
        let shown = |title: &str, duration_ms| {
            let mut track = ObservedTrack {
                title: title.into(),
                artists: vec!["C418".into()],
                album: None,
                duration_ms,
            };
            page.settle(&mut track, 2_000);
            track.duration_ms
        };
        // The length of the track before, still in the media controls.
        assert_eq!(shown("Sweden", 146_000), 215_500);
        // The length the media controls show once it plays.
        assert_eq!(shown("Sweden", 216_000), 215_500);
        // Another recording under the same name, and another track.
        assert_eq!(shown("Sweden", 265_000), 265_000);
        assert_eq!(shown("Dog", 146_000), 146_000);
    }

    fn track(title: &str, duration_ms: u32) -> ObservedTrack {
        ObservedTrack { title: title.into(), artists: vec!["A".into()], album: None, duration_ms }
    }

    fn settle() -> Settle {
        Settle::new(Duration::from_millis(100), Duration::from_millis(600))
    }

    #[test]
    fn a_stamp_becomes_an_age() {
        let now = UNIX_EPOCH_TICKS + 50_000_000;
        assert_eq!(age_of(now - 5_000_000, now), Some(Duration::from_millis(500)));
        assert_eq!(age_of(now + 1_000, now), Some(Duration::ZERO));
        assert_eq!(age_of(0, now), None);
        assert!(now_ticks() > UNIX_EPOCH_TICKS);
    }

    #[test]
    fn ticks_become_milliseconds() {
        assert_eq!(ticks_to_ms(2_085_620_000), 208_562);
        assert_eq!(ticks_to_ms(-5), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn the_first_complete_track_is_taken_at_once() {
        let mut settle = settle();
        let (shown, wait) = settle.step(Some(track("a", 1000)), Instant::now());
        assert_eq!(shown, Some(track("a", 1000)));
        assert_eq!(wait, None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_new_track_has_to_hold_still_before_it_is_shown() {
        let mut settle = settle();
        let t0 = Instant::now();
        settle.step(Some(track("a", 1000)), t0);
        let (shown, wait) = settle.step(Some(track("b", 2000)), t0);
        assert_eq!((shown, wait), (None, Some(Duration::from_millis(100))));
        assert!(settle.pending());
        let (shown, wait) = settle.step(Some(track("b", 2000)), t0 + Duration::from_millis(40));
        assert_eq!((shown, wait), (None, Some(Duration::from_millis(60))));
        let (shown, _) = settle.step(Some(track("b", 2000)), t0 + Duration::from_millis(100));
        assert_eq!(shown, Some(track("b", 2000)));
        assert!(!settle.pending());
    }

    #[tokio::test(start_paused = true)]
    async fn a_length_before_its_title_is_not_shown() {
        // Spotify: the duration is the new track's for a while, the title still the old one.
        let mut settle = settle();
        let t0 = Instant::now();
        settle.step(Some(track("old", 1000)), t0);
        let (shown, wait) = settle.step(Some(track("old", 2000)), t0);
        assert_eq!((shown, wait), (None, Some(Duration::from_millis(600))));
        // The title arrives 360 ms later and restarts the wait at the short settle time.
        let t1 = t0 + Duration::from_millis(360);
        let (shown, wait) = settle.step(Some(track("new", 2000)), t1);
        assert_eq!((shown, wait), (None, Some(Duration::from_millis(100))));
        let (shown, _) = settle.step(Some(track("new", 2000)), t1 + Duration::from_millis(100));
        assert_eq!(shown, Some(track("new", 2000)));
    }

    #[tokio::test(start_paused = true)]
    async fn a_blank_title_shows_no_track_and_the_old_one_returns_at_once() {
        let mut settle = settle();
        let t0 = Instant::now();
        settle.step(Some(track("a", 1000)), t0);
        assert_eq!(settle.step(None, t0), (None, None));
        assert_eq!(settle.step(Some(track("a", 1000)), t0).0, Some(track("a", 1000)));
    }

    #[test]
    fn states_follow_the_status() {
        assert_eq!(player_state(Status::Playing, true, false), PlayerState::Playing);
        assert_eq!(player_state(Status::Paused, true, false), PlayerState::Paused);
        assert_eq!(player_state(Status::Stopped, true, false), PlayerState::Paused);
        assert_eq!(player_state(Status::Playing, false, false), PlayerState::Loading);
        assert_eq!(player_state(Status::Paused, false, false), PlayerState::Idle);
        assert_eq!(player_state(Status::Paused, false, true), PlayerState::Loading);
        assert_eq!(player_state(Status::Changing, true, false), PlayerState::Loading);
    }
}
