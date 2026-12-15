// <wtl> project: orca | file: crates/players/src/win/qobuz.rs | author: watchthelight </wtl>
//! Qobuz, watched and driven through the page of its desktop app.
//!
//! The Qobuz app is a browser application. Orca starts it with a debugging port on the loopback
//! address (docs/decisions/0021-qobuz-through-its-page.md) and asks its page, by the scripts in
//! `crate::attach`, what it plays, and to load, play, pause, seek and set its volume. The app
//! lists no session in the Windows media controls, and its link scheme opens pages of the app
//! and cannot load a track, so there is no other way in: a Qobuz that runs without the port
//! is absent, and Orca offers to start it again.
//!
//! Its sound comes from its own program, so the mute is the Windows mixer's, as for Spotify
//! and TIDAL: a load holds the app muted until the track is paused, and the listener's own
//! mute is kept on every session the app opens.
//!
//! The page is asked what it shows a few times a second. The app writes its position down
//! every ten seconds or so; the script carries it forward, and a publication is made when the
//! state or the track changes, or when the position is not where the last one says.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use orca_protocol::{Capability, PlayerState, ProviderKind};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};

use super::youtube_music::{Seen, read, refused, worth_publishing};
use super::{held, player::keep_muted, raw};
use crate::attach::{self, AttachError, Control};
use crate::matching::{Verdict, valid_track_id, verify};
use crate::types::{CommandError, LoadError, LoadRequest, Loaded, Observation, Player, Position};

const PROVIDER: ProviderKind = ProviderKind::Qobuz;
/// The program whose sessions the mixer lists.
const PROGRAM: &str = "Qobuz.exe";
/// How often the page is asked what it shows.
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// Lengths may differ by this much and still be the same track. The catalog rounds to a second.
const DURATION_TOLERANCE_MS: u32 = 2_000;
/// What a command waits for the page to show it was done.
const CONFIRM: Duration = Duration::from_secs(2);

/// Holds the app muted in the mixer for the length of a load, and puts every session back as it
/// was on every path out. A process that is ended drops nothing: the note on disk is how the
/// next start of Orca knows (`held`).
struct Quiet {
    previous: HashMap<String, bool>,
    notes: Option<PathBuf>,
}

impl Quiet {
    fn begin(notes: Option<PathBuf>) -> Self {
        let mut previous = HashMap::new();
        let _ = raw::mute(PROGRAM, &mut previous);
        if let Some(folder) = &notes {
            held::write(folder, PROGRAM, previous.values().any(|muted| !muted));
        }
        Self { previous, notes }
    }

    /// Mutes a session the app opened since: it opens one when it first plays.
    fn again(&mut self) {
        let _ = raw::mute(PROGRAM, &mut self.previous);
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        let restored = raw::restore_mute(PROGRAM, &self.previous);
        if let Some(folder) = &self.notes
            && restored.is_ok()
        {
            held::clear(folder, PROGRAM);
        }
    }
}

/// The Qobuz desktop app, through its page.
pub struct QobuzPlayer {
    tx: Arc<watch::Sender<Observation>>,
    rx: watch::Receiver<Observation>,
    looking: JoinHandle<()>,
    /// Where a load keeps its note about the mute it holds.
    notes: Option<PathBuf>,
    /// Counts the listener's mutes, so that an older watch ends when a newer one starts.
    mute_turn: Arc<AtomicU64>,
}

impl std::fmt::Debug for QobuzPlayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QobuzPlayer").field("observation", &*self.rx.borrow()).finish()
    }
}

impl Drop for QobuzPlayer {
    fn drop(&mut self) {
        self.looking.abort();
    }
}

impl QobuzPlayer {
    /// Starts watching the page. The app does not have to be open: the player is absent until
    /// its page answers. `notes` is the folder for the note a load keeps while it holds the
    /// app muted.
    pub fn start(notes: Option<PathBuf>) -> Self {
        let (tx, rx) = watch::channel(Observation::new(PlayerState::Absent));
        let tx = Arc::new(tx);
        let looking = tokio::spawn(look(Arc::clone(&tx)));
        Self { tx, rx, looking, notes, mute_turn: Arc::new(AtomicU64::new(0)) }
    }

    /// Waits until the page shows what `test` wants, at most `patience`.
    async fn shown(&self, patience: Duration, test: impl Fn(&Seen) -> bool) -> Option<Seen> {
        let deadline = Instant::now() + patience;
        loop {
            if let Ok(answer) = attach::page_state(PROVIDER).await {
                let seen = read(PROVIDER, &answer);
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

/// Asks the page what it shows, a few times a second, and publishes what changed.
async fn look(tx: Arc<watch::Sender<Observation>>) {
    let mut changed = 0u64;
    loop {
        let asked = Instant::now();
        let answer = attach::page_state(PROVIDER).await;
        // The page's position is from the middle of the question, more or less.
        let at = asked + asked.elapsed() / 2;
        let now = Instant::now();
        let last = tx.borrow().clone();
        let next = match answer {
            Ok(answer) => {
                let seen = read(PROVIDER, &answer);
                worth_publishing(&last, &seen, now).then(|| Observation {
                    state: seen.state,
                    position: seen.position_ms.map(|ms| Position { ms, at }),
                    track: seen.track,
                    changed: 0,
                })
            }
            // The app is closed, or runs without the port.
            Err(AttachError::Closed | AttachError::Wrong(_)) => {
                (last.state != PlayerState::Absent).then(|| Observation::new(PlayerState::Absent))
            }
            // A slow or refused answer says nothing new.
            Err(_) => None,
        };
        if let Some(mut next) = next {
            changed += 1;
            next.changed = changed;
            tx.send_replace(next);
        }
        sleep(LOOK_EVERY.saturating_sub(asked.elapsed())).await;
    }
}

#[async_trait]
impl Player for QobuzPlayer {
    fn provider(&self) -> ProviderKind {
        PROVIDER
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
        self.tx.subscribe()
    }

    async fn load(&self, request: &LoadRequest) -> Result<Loaded, LoadError> {
        let started = Instant::now();
        if !valid_track_id(PROVIDER, &request.id) {
            return Err(LoadError::Unavailable(format!("{:?} is not a track id", request.id)));
        }
        // The app starts the track it is given and is paused a moment later: muted from before
        // the request until it is seen paused.
        let mut quiet = Quiet::begin(self.notes.clone());
        match attach::load(PROVIDER, &request.id, request.start_ms).await {
            Ok(_) => {}
            Err(AttachError::Closed | AttachError::Wrong(_)) => {
                return Err(LoadError::Player("Qobuz is not open with its port".into()));
            }
            Err(AttachError::Timeout) => return Err(LoadError::Timeout),
            Err(AttachError::Refused(why)) if why.contains("cannot play") => {
                return Err(LoadError::Unavailable(why));
            }
            Err(AttachError::Refused(why)) if why.contains("did not answer in time") => {
                return Err(LoadError::Timeout);
            }
            Err(error) => return Err(LoadError::Player(error.to_string())),
        }
        quiet.again();
        let wanted = request.id.clone();
        let seen = self
            .shown(CONFIRM, |seen| {
                seen.id.as_deref() == Some(wanted.as_str()) && seen.track.is_some()
            })
            .await
            .ok_or(LoadError::Timeout)?;
        let track = seen.track.clone().ok_or(LoadError::Timeout)?;
        let verdict = verify(&request.expect, &track, DURATION_TOLERANCE_MS);
        if seen.state != PlayerState::Paused || matches!(verdict, Verdict::Mismatch(_)) {
            let _ = attach::control(PROVIDER, Control::Pause).await;
            let _ = self.shown(CONFIRM, |seen| seen.state == PlayerState::Paused).await;
        }
        if let Verdict::Mismatch(why) = verdict {
            return Err(LoadError::Mismatch(why));
        }
        drop(quiet);
        Ok(Loaded {
            took: started.elapsed(),
            track,
            preview: verdict == Verdict::Preview,
            position_ms: seen.position_ms.unwrap_or(request.start_ms),
            focus_restored: None,
        })
    }

    async fn play(&self) -> Result<(), CommandError> {
        attach::control(PROVIDER, Control::Play).await.map(|_| ()).map_err(refused)
    }

    async fn pause(&self) -> Result<(), CommandError> {
        attach::control(PROVIDER, Control::Pause).await.map(|_| ()).map_err(refused)
    }

    async fn seek(&self, position_ms: u32) -> Result<(), CommandError> {
        attach::control(PROVIDER, Control::Seek(position_ms)).await.map_err(refused)?;
        self.shown(CONFIRM, |seen| {
            seen.position_ms.is_some_and(|ms| ms.abs_diff(position_ms) <= 1_500)
        })
        .await
        .map(|_| ())
        .ok_or(CommandError::Timeout)
    }

    async fn volume(&self) -> Option<f32> {
        attach::control(PROVIDER, Control::Level).await.ok().flatten()
    }

    async fn set_volume(&self, level: f32) -> Result<(), CommandError> {
        if !(0.0..=1.0).contains(&level) {
            return Err(CommandError::Invalid(format!("volume {level} is outside 0 to 1")));
        }
        attach::control(PROVIDER, Control::Volume(level)).await.map(|_| ()).map_err(refused)
    }

    fn muted(&self) -> bool {
        raw::mute_held(PROGRAM)
    }

    /// Mutes or unmutes the app in the Windows mixer, on this computer only. The mute is held
    /// on every session the app opens while it lasts.
    async fn set_muted(&self, muted: bool) -> Result<(), CommandError> {
        let turn = self.mute_turn.fetch_add(1, Ordering::Relaxed) + 1;
        raw::hold_mute(PROGRAM, muted);
        if let Err(error) = raw::set_mute(PROGRAM, muted) {
            raw::hold_mute(PROGRAM, false);
            if let Some(folder) = &self.notes {
                held::clear_own(folder, PROGRAM);
            }
            return Err(CommandError::Failed(error.to_string()));
        }
        if let Some(folder) = &self.notes {
            if muted {
                held::write_own(folder, PROGRAM);
            } else {
                held::clear_own(folder, PROGRAM);
            }
        }
        if muted {
            keep_muted(PROGRAM, Arc::clone(&self.mute_turn), turn);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_page_answer_is_read_into_the_contract() {
        let answer = json!({
            "ok": true, "state": "playing", "id": "124039560", "title": "Hot Milk",
            "artists": ["Snail's House"], "album": "Ordinary Songs 2",
            "durationMs": 246_583, "positionMs": 12_000, "level": 1.0, "muted": false,
        });
        let seen = read(PROVIDER, &answer);
        assert_eq!(seen.state, PlayerState::Playing);
        assert_eq!(seen.id.as_deref(), Some("124039560"));
        assert_eq!(seen.track.expect("a track").duration_ms, 246_583);
        assert_eq!(seen.position_ms, Some(12_000));
    }

    #[test]
    fn a_track_the_page_has_not_named_yet_is_no_track() {
        // The app names a track a moment after it holds it.
        let answer = json!({
            "ok": true, "state": "buffering", "id": "124039560", "title": "",
            "artists": [], "album": null, "durationMs": 0, "positionMs": 0,
        });
        let seen = read(PROVIDER, &answer);
        assert_eq!(seen.state, PlayerState::Loading);
        assert_eq!(seen.id.as_deref(), Some("124039560"));
        assert!(seen.track.is_none());
    }

    #[test]
    fn a_youtube_id_is_not_a_qobuz_track() {
        let answer =
            json!({ "ok": true, "state": "paused", "id": "5w3rRFWzjcM", "title": "Sweden" });
        assert!(read(PROVIDER, &answer).id.is_none());
    }
}
