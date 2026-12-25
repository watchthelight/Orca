// <wtl> project: orca | file: crates/players/src/win/web.rs | author: watchthelight </wtl>
//! A player that is a web page, watched and driven through its page alone: YouTube Music, and
//! Apple Music's web player.
//!
//! Neither is a desktop program here. Orca opens the page in Microsoft Edge in app mode, in
//! a profile of its own and with a debugging port on the loopback address
//! (docs/decisions/0020-youtube-music-through-its-page.md,
//! docs/decisions/0023-apple-music-through-its-page.md). Its sound plays from the browser,
//! whose entry in the Windows mixer and whose media session other pages and windows of the same
//! browser can share. So nothing here goes through the mixer or the media controls: the state,
//! the track, the position, the volume and the mute are read and set through the page, by the
//! scripts in `crate::attach`.
//!
//! The page is asked what it shows a few times a second. A publication is made when the state
//! or the track changes, or when the position is not where the last one, carried forward, says.
//!
//! A track is told apart from others by title, artists and length, and a page can change those
//! while it plays one track: YouTube Music's artist is the channel's name until the page names
//! the artists. The page's id says whether it is the same track, so a loaded track keeps what
//! it landed with ([`LoadedTrack`]).
//!
//! YouTube Music without Premium plays advertisements before some tracks. The page reports one
//! as it plays; Orca shows the player as loading meanwhile and does not touch the advertisement.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use orca_protocol::{Capability, PlayerState, ProviderKind};
use serde_json::Value;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};

use crate::attach::{self, AttachError, Control};
use crate::matching::{Verdict, valid_track_id, verify};
use crate::types::{
    CommandError, LoadError, LoadRequest, Loaded, Observation, ObservedTrack, Player, Position,
};

/// How often the page is asked what it shows.
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// How far the page's position may be from the last one carried forward before it is published
/// again. The page reads to the millisecond; a question takes a few. It has to be well under
/// what the follower corrects by: at 400 ms a correction of 140 ms was never published, the
/// follower went on reading the old error and corrected again (seen with Qobuz on 2026-12-15).
pub(super) const POSITION_SLACK_MS: u32 = 60;
/// Lengths may differ by this much and still be the same track. The catalog rounds to a second.
const DURATION_TOLERANCE_MS: u32 = 2_000;
/// What a command waits for the page to show it was done.
const CONFIRM: Duration = Duration::from_secs(2);

/// What the page said, read into the types of the contract.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Seen {
    pub(super) state: PlayerState,
    pub(super) id: Option<String>,
    pub(super) track: Option<ObservedTrack>,
    pub(super) position_ms: Option<u32>,
    pub(super) muted: bool,
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn millis(value: &Value, key: &str) -> Option<u32> {
    value
        .get(key)
        .and_then(Value::as_f64)
        .filter(|ms| ms.is_finite() && *ms >= 0.0)
        .map(|ms| ms.min(f64::from(u32::MAX)) as u32)
}

/// Reads the answer of a page's `state` question, for a player that is watched through its
/// page (YouTube Music, and Qobuz in `super::qobuz`). An advertisement counts as loading: the
/// track behind it is not playing yet.
pub(super) fn read(provider: ProviderKind, answer: &Value) -> Seen {
    let state = match answer.get("state").and_then(Value::as_str) {
        Some("playing") => PlayerState::Playing,
        Some("paused") | Some("ended") => PlayerState::Paused,
        Some("buffering") | Some("advert") => PlayerState::Loading,
        _ => PlayerState::Idle,
    };
    let id = text(answer, "id").filter(|id| valid_track_id(provider, id));
    let title = text(answer, "title").unwrap_or_default();
    let advert = answer.get("state").and_then(Value::as_str) == Some("advert");
    let track = (id.is_some() && !title.is_empty() && !advert).then(|| ObservedTrack {
        title,
        artists: answer
            .get("artists")
            .and_then(Value::as_array)
            .map(|all| all.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default(),
        album: text(answer, "album"),
        duration_ms: millis(answer, "durationMs").unwrap_or(0),
    });
    let position_ms = if track.is_some() { millis(answer, "positionMs") } else { None };
    // A track that is loaded and not started reads as stopped. It waits to be played, as a
    // paused one does.
    let state =
        if state == PlayerState::Idle && track.is_some() { PlayerState::Paused } else { state };
    let muted = answer.get("muted").and_then(Value::as_bool).unwrap_or(false);
    Seen { state, id, track, position_ms, muted }
}

/// Whether what the page shows now differs from what was last published, so that it is
/// published again.
pub(super) fn worth_publishing(last: &Observation, seen: &Seen, now: Instant) -> bool {
    if last.state != seen.state || last.track != seen.track {
        return true;
    }
    match (last.position_at(now), seen.position_ms) {
        (Some(carried), Some(shown)) => carried.abs_diff(shown) > POSITION_SLACK_MS,
        (None, None) => false,
        _ => true,
    }
}

/// Remembers that the page was sent somewhere, until where it went is published.
///
/// A move of less than [`POSITION_SLACK_MS`] is not news by itself, and the follower would go on
/// reading the position from before it: it took the seek for lost and made it again.
#[derive(Debug, Default)]
pub(super) struct Sought(Mutex<Option<Instant>>);

impl Sought {
    /// The page did a seek, and was seen to, just now.
    pub(super) fn mark(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    }

    /// Whether what the page showed at `at` is the first look since a seek.
    pub(super) fn due(&self, at: Instant) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take_if(|sought| at >= *sought)
            .is_some()
    }
}

/// The track a load left in the page, as the load answered it. Every publication under the same
/// id carries the same details: with others the Pod takes it for another track and goes on to
/// the next one. An id the listener picks in the page is another track and shows as it is.
///
/// It stays until the next load. While that load runs, an older answer of the page can still
/// come in, so another id does not take it away.
#[derive(Clone, Debug, PartialEq)]
struct LoadedTrack {
    id: String,
    track: ObservedTrack,
}

impl LoadedTrack {
    /// Gives what the page shows the loaded track's details, if it is that track. A page that
    /// names no track, as during an advertisement, still shows none.
    fn settle(&self, seen: &mut Seen) {
        if seen.id.as_deref() == Some(self.id.as_str())
            && let Some(track) = seen.track.as_mut()
        {
            track.clone_from(&self.track);
        }
    }
}

struct Shared {
    tx: watch::Sender<Observation>,
    loaded: Mutex<Option<LoadedTrack>>,
    sought: Sought,
    /// The listener holds this player muted on this computer.
    muted: AtomicBool,
    /// The page plays an advertisement now.
    advert: AtomicBool,
}

impl Shared {
    fn new() -> Self {
        Self {
            tx: watch::channel(Observation::new(PlayerState::Absent)).0,
            loaded: Mutex::new(None),
            sought: Sought::default(),
            muted: AtomicBool::new(false),
            advert: AtomicBool::new(false),
        }
    }

    /// Notes the track a load left in the page.
    fn landed(&self, id: &str, track: &ObservedTrack) {
        *self.loaded.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(LoadedTrack { id: id.to_owned(), track: track.clone() });
    }

    /// Notes whether the page plays an advertisement. A change is news even where nothing else
    /// about the player changed, since a load waits longer behind one.
    fn note_advert(&self, on: bool) {
        if self.advert.swap(on, Ordering::Relaxed) != on {
            self.tx.send_modify(|last| last.changed += 1);
        }
    }

    /// Publishes what the page showed at `at`, if it is news.
    fn show(&self, mut seen: Seen, at: Instant) {
        // Held until it is published, so that a load that lands now is not followed by the
        // details from before it.
        let loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(loaded) = loaded.as_ref() {
            loaded.settle(&mut seen);
        }
        let due = self.sought.due(at);
        self.tx.send_if_modified(|last| {
            // Compare and publish the position at the same instant.
            if !due && !worth_publishing(last, &seen, at) {
                return false;
            }
            *last = Observation {
                state: seen.state,
                position: seen.position_ms.map(|ms| Position { ms, at }),
                track: seen.track,
                changed: last.changed + 1,
            };
            true
        });
    }

    /// Publishes that the player is absent, once.
    fn gone(&self) {
        self.tx.send_if_modified(|last| {
            if last.state == PlayerState::Absent {
                return false;
            }
            *last =
                Observation { changed: last.changed + 1, ..Observation::new(PlayerState::Absent) };
            true
        });
    }
}

/// The page of a web player in the window Orca opened.
pub struct WebPlayer {
    provider: ProviderKind,
    shared: Arc<Shared>,
    rx: watch::Receiver<Observation>,
    looking: JoinHandle<()>,
}

impl std::fmt::Debug for WebPlayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebPlayer")
            .field("provider", &self.provider)
            .field("observation", &*self.rx.borrow())
            .finish()
    }
}

impl Drop for WebPlayer {
    fn drop(&mut self) {
        self.looking.abort();
    }
}

impl WebPlayer {
    /// Starts watching the page of `provider`, which has to be a player that is a web page
    /// (`attach::web_page`). The window does not have to be open: the player is absent until it
    /// is, and comes in when the page answers.
    pub fn start(provider: ProviderKind) -> Self {
        let shared = Arc::new(Shared::new());
        let rx = shared.tx.subscribe();
        let looking = tokio::spawn(look(provider, Arc::clone(&shared)));
        Self { provider, shared, rx, looking }
    }

    /// What the listener calls the player.
    fn name(&self) -> &'static str {
        match self.provider {
            ProviderKind::AppleMusic => "Apple Music",
            ProviderKind::SoundCloud => "SoundCloud",
            _ => "YouTube Music",
        }
    }

    /// Waits until the page shows what `test` wants, at most `patience`.
    async fn shown(&self, patience: Duration, test: impl Fn(&Seen) -> bool) -> Option<Seen> {
        let deadline = Instant::now() + patience;
        loop {
            if let Ok(answer) = attach::page_state(self.provider).await {
                let seen = read(self.provider, &answer);
                if test(&seen) {
                    return Some(seen);
                }
            }
            if Instant::now() >= deadline {
                return None;
            }
            sleep(Duration::from_millis(60)).await;
        }
    }
}

pub(super) fn refused(error: AttachError) -> CommandError {
    match error {
        AttachError::Closed | AttachError::Wrong(_) => CommandError::NoPlayer,
        AttachError::Timeout => CommandError::Timeout,
        other => CommandError::Rejected(other.to_string()),
    }
}

// A single slow poll can recover. After a longer gap stop projecting an
// old play position or advertising a commercial that has gone away.
const STALE_PAGE: Duration = Duration::from_secs(5);

fn page_gone(error: &AttachError, unanswered: Duration) -> bool {
    matches!(error, AttachError::Closed | AttachError::Wrong(_)) || unanswered >= STALE_PAGE
}

/// Asks the page what it shows, a few times a second, and publishes what changed. Keeps a mute
/// the listener holds: the page takes its mute off when the listener presses its own button.
async fn look(provider: ProviderKind, shared: Arc<Shared>) {
    let mut answered = Instant::now();
    loop {
        let asked = Instant::now();
        let answer = attach::page_state(provider).await;
        // The page's position is from the middle of the question, more or less.
        let now = Instant::now();
        let at = asked + (now - asked) / 2;
        match answer {
            Ok(answer) => {
                answered = now;
                let seen = read(provider, &answer);
                let advert = answer.get("state").and_then(Value::as_str) == Some("advert");
                shared.note_advert(advert);
                let holds = shared.muted.load(Ordering::Relaxed);
                if holds && !seen.muted && seen.track.is_some() {
                    let _ = attach::control(provider, Control::Mute(true)).await;
                } else if left_muted(provider, holds, &answer) {
                    let _ = attach::control(provider, Control::Mute(false)).await;
                }
                shared.show(seen, at);
            }
            Err(error) if page_gone(&error, now - answered) => {
                shared.note_advert(false);
                shared.gone();
            }
            // A slow or refused answer says nothing new.
            Err(_) => {}
        }
        sleep(LOOK_EVERY.saturating_sub(asked.elapsed())).await;
    }
}

#[async_trait]
impl Player for WebPlayer {
    fn provider(&self) -> ProviderKind {
        self.provider
    }

    fn capabilities(&self) -> Vec<Capability> {
        if self.rx.borrow().state == PlayerState::Absent {
            return Vec::new();
        }
        vec![
            Capability::ObserveTrack,
            Capability::Position,
            Capability::Play,
            Capability::Pause,
            Capability::Seek,
            Capability::LoadTrack,
            Capability::Search,
            Capability::Artwork,
        ]
    }

    fn observe(&self) -> Observation {
        self.rx.borrow().clone()
    }

    fn watch(&self) -> watch::Receiver<Observation> {
        self.rx.clone()
    }

    async fn load(&self, request: &LoadRequest) -> Result<Loaded, LoadError> {
        let started = Instant::now();
        if !valid_track_id(self.provider, &request.id) {
            return Err(LoadError::Unavailable(format!("{:?} is not a track id", request.id)));
        }
        match attach::load(self.provider, &request.id, request.start_ms).await {
            Ok(_) => {}
            Err(AttachError::Closed | AttachError::Wrong(_)) => {
                return Err(LoadError::Player(format!("the {} window is not open", self.name())));
            }
            Err(AttachError::Timeout) => return Err(LoadError::Timeout),
            Err(AttachError::Refused(why)) if why.contains("cannot play") => {
                return Err(LoadError::Unavailable(why));
            }
            Err(error) => return Err(LoadError::Player(error.to_string())),
        }
        let wanted = request.id.clone();
        let seen = self
            .shown(CONFIRM, |seen| {
                seen.id.as_deref() == Some(wanted.as_str()) && seen.track.is_some()
            })
            .await
            .ok_or(LoadError::Timeout)?;
        let track = seen.track.clone().ok_or(LoadError::Timeout)?;
        let verdict = verify(&request.expect, &track, DURATION_TOLERANCE_MS);
        if let Verdict::Mismatch(why) = verdict {
            let _ = attach::control(self.provider, Control::Pause).await;
            return Err(LoadError::Mismatch(why));
        }
        self.shared.landed(&request.id, &track);
        // The script paused it; a page that started it again anyway is paused once more.
        if seen.state == PlayerState::Playing {
            let _ = attach::control(self.provider, Control::Pause).await;
        }
        Ok(Loaded {
            took: started.elapsed(),
            track,
            preview: verdict == Verdict::Preview,
            position_ms: seen.position_ms.unwrap_or(request.start_ms),
            focus_restored: None,
        })
    }

    async fn play(&self) -> Result<(), CommandError> {
        attach::control(self.provider, Control::Play).await.map(|_| ()).map_err(refused)
    }

    async fn pause(&self) -> Result<(), CommandError> {
        attach::control(self.provider, Control::Pause).await.map(|_| ()).map_err(refused)
    }

    async fn seek(&self, position_ms: u32) -> Result<(), CommandError> {
        attach::control(self.provider, Control::Seek(position_ms)).await.map_err(refused)?;
        self.shown(CONFIRM, |seen| {
            seen.position_ms.is_some_and(|ms| ms.abs_diff(position_ms) <= 1_500)
        })
        .await
        .map(|_| self.shared.sought.mark())
        .ok_or(CommandError::Timeout)
    }

    async fn volume(&self) -> Option<f32> {
        attach::control(self.provider, Control::Level).await.ok().flatten()
    }

    async fn set_volume(&self, level: f32) -> Result<(), CommandError> {
        if !(0.0..=1.0).contains(&level) {
            return Err(CommandError::Invalid(format!("volume {level} is outside 0 to 1")));
        }
        attach::control(self.provider, Control::Volume(level)).await.map(|_| ()).map_err(refused)
    }

    fn muted(&self) -> bool {
        self.shared.muted.load(Ordering::Relaxed)
    }

    fn advert(&self) -> bool {
        self.shared.advert.load(Ordering::Relaxed)
    }

    /// Mutes or unmutes the page's own player. The browser's mixer entry is shared with other
    /// pages, so the mute is the page's, and the watch keeps it on while it is held.
    async fn set_muted(&self, muted: bool) -> Result<(), CommandError> {
        self.shared.muted.store(muted, Ordering::Relaxed);
        if let Err(error) = attach::control(self.provider, Control::Mute(muted)).await {
            if muted {
                self.shared.muted.store(false, Ordering::Relaxed);
            }
            return Err(refused(error));
        }
        Ok(())
    }
}

/// Whether the page is muted by a mute nobody holds any more.
///
/// Apple Music's page has no mute of its own: Orca's is the volume at 0 with the level it had
/// kept beside it, so a page that says "muted" was muted by Orca and by nobody else. The player
/// keeps its volume over a restart of its window. A window that was closed while Orca held it
/// muted, or an Orca that ended without its farewell, would leave the listener a player that
/// is silent for no reason they can see, so that mute is lifted and the level comes back.
///
/// YouTube Music's page has a mute button, which the listener may have pressed: that one is left
/// alone. Orca's mute there is the player at level 0 under a slider that stays where it was,
/// and the page says apart whether it is on (`orcaMuted`). The browser pauses a page that is
/// muted by its button and hidden, and keeps one at level 0 playing (measured 2026-12-25).
fn left_muted(provider: ProviderKind, holds: bool, answer: &Value) -> bool {
    let word = match provider {
        ProviderKind::AppleMusic => "muted",
        ProviderKind::YoutubeMusic => "orcaMuted",
        _ => return false,
    };
    !holds && answer.get(word).and_then(Value::as_bool) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mute_nobody_holds_is_lifted_only_where_the_mute_is_orcas_own() {
        let (on, off) = (json!({ "muted": true }), json!({ "muted": false }));
        assert!(left_muted(ProviderKind::AppleMusic, false, &on));
        assert!(!left_muted(ProviderKind::AppleMusic, true, &on));
        assert!(!left_muted(ProviderKind::AppleMusic, false, &off));
        // YouTube Music's page has a mute button the listener may have pressed.
        assert!(!left_muted(ProviderKind::YoutubeMusic, false, &on));
        let orcas = json!({ "muted": true, "orcaMuted": true });
        assert!(left_muted(ProviderKind::YoutubeMusic, false, &orcas));
        assert!(!left_muted(ProviderKind::YoutubeMusic, true, &orcas));
    }

    const PROVIDER: ProviderKind = ProviderKind::YoutubeMusic;
    use serde_json::json;

    fn answer(state: &str, position: u32) -> Value {
        json!({
            "ok": true, "state": state, "id": "5w3rRFWzjcM", "title": "Sweden",
            "artists": ["C418"], "album": "Minecraft - Volume Alpha",
            "durationMs": 215_000, "positionMs": position, "level": 0.5, "muted": false,
        })
    }

    #[test]
    fn youtube_music_brief_timeouts_do_not_hide_a_player_but_stale_pages_expire() {
        assert!(page_gone(&AttachError::Closed, Duration::ZERO));
        assert!(page_gone(&AttachError::Wrong("closed tab".into()), Duration::ZERO));
        for error in [
            AttachError::Timeout,
            AttachError::Page("loading".into()),
            AttachError::Refused("busy".into()),
        ] {
            assert!(!page_gone(&error, LOOK_EVERY));
            assert!(page_gone(&error, STALE_PAGE));
        }
        let absent = Observation::new(PlayerState::Absent);
        let reopened = read(PROVIDER, &answer("playing", 5400));
        assert!(worth_publishing(&absent, &reopened, Instant::now()));
    }

    #[test]
    fn a_small_correction_is_published() {
        let now = Instant::now();
        let track = ObservedTrack {
            title: "Sweden".into(),
            artists: vec!["C418".into()],
            album: None,
            duration_ms: 215_000,
        };
        let last = Observation {
            state: PlayerState::Playing,
            track: Some(track.clone()),
            position: Some(Position { ms: 30_000, at: now }),
            changed: 1,
        };
        let seen = |ms| Seen {
            state: PlayerState::Playing,
            id: Some("5w3rRFWzjcM".into()),
            track: Some(track.clone()),
            position_ms: Some(ms),
            muted: false,
        };
        // Where the last one says: nothing new. 140 ms off, as after a correction: published.
        assert!(!worth_publishing(&last, &seen(30_020), now));
        assert!(worth_publishing(&last, &seen(29_860), now));
        assert!(worth_publishing(&last, &seen(30_140), now));
    }

    #[test]
    fn a_seek_is_published_however_short_it_was() {
        let shared = Shared::new();
        let mut rx = shared.tx.subscribe();
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        shared.show(read(PROVIDER, &answer("playing", 30_000)), start);
        assert!(rx.has_changed().expect("open"));
        rx.borrow_and_update();
        // Discord Sync moved the player by 50 ms.
        *shared.sought.0.lock().expect("sought") = Some(after(1_000));
        // A look from before the seek, answered after it, is not the news.
        shared.show(read(PROVIDER, &answer("playing", 30_990)), after(990));
        assert!(!rx.has_changed().expect("open"));
        shared.show(read(PROVIDER, &answer("playing", 31_150)), after(1_100));
        assert_eq!(rx.borrow_and_update().position.map(|at| at.ms), Some(31_150));
        // Once is enough.
        shared.show(read(PROVIDER, &answer("playing", 31_400)), after(1_350));
        assert!(!rx.has_changed().expect("open"));
    }

    #[test]
    fn the_page_answer_is_read_into_the_contract() {
        let seen = read(PROVIDER, &answer("playing", 12_000));
        assert_eq!(seen.state, PlayerState::Playing);
        assert_eq!(seen.id.as_deref(), Some("5w3rRFWzjcM"));
        let track = seen.track.expect("a track");
        assert_eq!(track.title, "Sweden");
        assert_eq!(track.artists, vec!["C418".to_owned()]);
        assert_eq!(track.duration_ms, 215_000);
        assert_eq!(seen.position_ms, Some(12_000));
    }

    /// The page can come to an advertisement from a state that looks the same from outside.
    #[test]
    fn an_advertisement_is_told_when_it_starts_and_when_it_ends() {
        let shared = Shared::new();
        let mut news = shared.tx.subscribe();
        shared.note_advert(false);
        assert!(!news.has_changed().expect("the sender is there"));
        for on in [true, false] {
            shared.note_advert(on);
            assert!(news.has_changed().expect("the sender is there"));
            news.mark_unchanged();
            shared.note_advert(on);
            assert!(!news.has_changed().expect("the sender is there"), "said once");
        }
    }

    #[test]
    fn an_advertisement_is_loading_and_shows_no_track() {
        let seen = read(PROVIDER, &answer("advert", 0));
        assert_eq!(seen.state, PlayerState::Loading);
        assert!(seen.track.is_none());
        assert!(seen.position_ms.is_none());
    }

    #[test]
    fn an_id_that_is_not_one_is_not_taken() {
        let mut odd = answer("paused", 0);
        odd["id"] = json!("not an id at all");
        let seen = read(PROVIDER, &odd);
        assert!(seen.id.is_none() && seen.track.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn a_position_that_follows_the_clock_is_not_published_again() {
        let start = Instant::now();
        let first = read(PROVIDER, &answer("playing", 10_000));
        let published = Observation {
            state: first.state,
            track: first.track.clone(),
            position: Some(Position { ms: 10_000, at: start }),
            changed: 1,
        };
        let later = start + Duration::from_millis(1_000);
        assert!(!worth_publishing(&published, &read(PROVIDER, &answer("playing", 11_050)), later));
        assert!(worth_publishing(&published, &read(PROVIDER, &answer("playing", 30_000)), later));
        assert!(worth_publishing(&published, &read(PROVIDER, &answer("paused", 11_000)), later));
    }

    /// A page with a track loaded from it, and what the load answered.
    fn landed(provider: ProviderKind, answer: &Value) -> (Shared, ObservedTrack) {
        let shared = Shared::new();
        let seen = read(provider, answer);
        let (id, track) = (seen.id.clone().expect("an id"), seen.track.clone().expect("a track"));
        shared.landed(&id, &track);
        shared.show(seen, Instant::now());
        (shared, track)
    }

    #[test]
    fn details_that_change_under_the_same_id_stay_the_loaded_track() {
        for (provider, id) in [
            (ProviderKind::YoutubeMusic, "5w3rRFWzjcM"),
            (ProviderKind::AppleMusic, "1440857781"),
            (ProviderKind::SoundCloud, "293605712"),
        ] {
            // The page names the channel first and the artists once its media session is filled.
            let mut page = answer("paused", 0);
            page["id"] = json!(id);
            page["artists"] = json!(["C418 - Topic"]);
            page["album"] = Value::Null;
            let (shared, track) = landed(provider, &page);
            for (key, value) in [
                ("artists", json!(["C418"])),
                ("album", json!("Minecraft - Volume Alpha")),
                ("durationMs", json!(215_021)),
                ("title", json!("Sweden (Remastered)")),
            ] {
                page["state"] = json!("playing");
                page["positionMs"] = json!(page["positionMs"].as_u64().expect("a place") + 9_000);
                page[key] = value;
                shared.show(read(provider, &page), Instant::now());
                let shown = shared.tx.borrow().clone();
                assert_eq!(shown.track.as_ref(), Some(&track), "{provider:?}: {key} changed");
                // The rest of the answer is passed on.
                assert_eq!(shown.state, PlayerState::Playing);
                assert_eq!(
                    shown.position.map(|position| u64::from(position.ms)),
                    page["positionMs"].as_u64()
                );
            }
        }
    }

    #[test]
    fn a_new_id_is_another_track() {
        let (shared, track) = landed(PROVIDER, &answer("playing", 5_000));
        let mut picked = answer("playing", 0);
        picked["id"] = json!("aBcDeFgHiJk");
        picked["title"] = json!("Wet Hands");
        shared.show(read(PROVIDER, &picked), Instant::now());
        let shown = shared.tx.borrow().track.clone().expect("a track");
        assert_eq!(shown.title, "Wet Hands");
        assert_ne!(shown, track);
        // Back on the loaded one, with the details the page has for it by now.
        let mut back = answer("playing", 6_000);
        back["artists"] = json!(["Daniel Rosenfeld"]);
        shared.show(read(PROVIDER, &back), Instant::now());
        assert_eq!(shared.tx.borrow().track.as_ref(), Some(&track));
    }

    #[test]
    fn the_next_load_replaces_the_details_that_are_kept() {
        let (shared, _) = landed(PROVIDER, &answer("playing", 5_000));
        let mut next = answer("paused", 0);
        next["id"] = json!("aBcDeFgHiJk");
        next["title"] = json!("Wet Hands");
        let track = read(PROVIDER, &next).track.expect("a track");
        shared.landed("aBcDeFgHiJk", &track);
        // An answer from before the load does not take the new track's details away.
        shared.show(read(PROVIDER, &answer("playing", 5_200)), Instant::now());
        assert_eq!(shared.tx.borrow().track.as_ref().expect("a track").title, "Sweden");
        next["durationMs"] = json!(90_017);
        shared.show(read(PROVIDER, &next), Instant::now());
        assert_eq!(shared.tx.borrow().track.as_ref(), Some(&track));
    }

    #[test]
    fn an_advertisement_over_the_loaded_track_still_shows_no_track() {
        let (shared, _) = landed(PROVIDER, &answer("playing", 5_000));
        shared.show(read(PROVIDER, &answer("advert", 0)), Instant::now());
        assert!(shared.tx.borrow().track.is_none());
        shared.gone();
        let gone = shared.tx.borrow().changed;
        shared.gone();
        assert_eq!(shared.tx.borrow().changed, gone, "said once");
    }
}
