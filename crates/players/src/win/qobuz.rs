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
//! The app's own seek goes to a whole second: it rounds what it is given before it tells its
//! sound engine (read on Qobuz 8.3.0 on 2026-12-15). A correction of a fraction of a second
//! can therefore not be asked for as a place. It is asked for as a moment instead: Orca waits
//! until the track ought to be at the next whole second and sends that second then
//! ([`timed_seek`]).
//!
//! The page is asked what it shows a few times a second. The app writes its position down
//! every ten seconds or so; the script carries it forward, and a publication is made when the
//! state or the track changes, or when the position is not where the last one says.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use orca_protocol::{Capability, PlayerState, ProviderKind};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};

use super::web::{Seen, Sought, read, refused, worth_publishing};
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
/// From sending a seek to the sound being there: the question to the page and the app's own
/// way to its sound engine. The app's record of its position was 10 ms behind a seek on the
/// development machine on 2026-12-15, and a question took about 5.
const SEEK_TAKES_MS: u32 = 20;
/// How long a load that ended without an answer is watched for its track. The app was seen to
/// start a track two seconds after Orca had given up on it (2026-12-21).
const LATE: Duration = Duration::from_secs(30);

/// Where and when to send a seek so that a playing track is at `position_ms` now: the next
/// whole second the track can be sent to in time, and how long to wait before sending it.
/// `None` when that second is too near the end of the track, and the place is sent as it is.
fn timed_seek(position_ms: u32, length_ms: u32) -> Option<(u32, Duration)> {
    let second = position_ms.saturating_add(SEEK_TAKES_MS).div_ceil(1000).checked_mul(1000)?;
    if length_ms != 0 && second.saturating_add(2000) >= length_ms {
        return None;
    }
    let wait = second - position_ms - SEEK_TAKES_MS.min(second - position_ms);
    Some((second, Duration::from_millis(u64::from(wait))))
}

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

/// The watch over a load that ended without an answer, while there is one.
type LateWatch = Arc<Mutex<Option<JoinHandle<()>>>>;

/// A load under way, with the mute it holds. One that is dropped before [`Loading::over`] gave
/// up or was called off, and the app may still start its track: the mute stays, and the track
/// is watched for ([`catch_late`]).
struct Loading {
    quiet: Option<Quiet>,
    wanted: String,
    late: LateWatch,
}

impl Loading {
    /// Mutes the sessions the app opened since.
    fn again(&mut self) {
        if let Some(quiet) = &mut self.quiet {
            quiet.again();
        }
    }

    /// The app has answered: nothing comes late, and the mute ends.
    fn over(mut self) {
        self.quiet = None;
    }
}

impl Drop for Loading {
    fn drop(&mut self) {
        let Some(quiet) = self.quiet.take() else { return };
        // Without a runtime the program is ending, and the mute ends with it.
        let Ok(runtime) = tokio::runtime::Handle::try_current() else { return };
        let watch = runtime.spawn(catch_late(quiet, std::mem::take(&mut self.wanted)));
        let mut slot = self.late.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(older) = slot.replace(watch) {
            older.abort();
        }
    }
}

/// What the page shows while a late track is watched for.
#[derive(Debug, PartialEq, Eq)]
enum Late {
    /// Nothing to do yet.
    Wait,
    /// The track came and starts, or plays: pause it.
    Pause,
    /// The track is there and paused after Orca paused it.
    Held,
    /// Something else plays, which the listener wants to hear.
    Other,
}

fn late_step(seen: &Seen, wanted: &str, pressed: bool) -> Late {
    let came = seen.id.as_deref() == Some(wanted);
    match seen.state {
        PlayerState::Playing if !came => Late::Other,
        PlayerState::Playing | PlayerState::Loading if came => Late::Pause,
        PlayerState::Paused if came && pressed => Late::Held,
        _ => Late::Wait,
    }
}

/// Pauses the track of a load nobody waits for any more, if the app starts it after all, and
/// keeps the app muted until then.
async fn catch_late(mut quiet: Quiet, wanted: String) {
    let deadline = Instant::now() + LATE;
    let mut pressed = false;
    while Instant::now() < deadline {
        if let Ok(answer) = attach::page_state(PROVIDER).await {
            match late_step(&read(PROVIDER, &answer), &wanted, pressed) {
                Late::Wait => {}
                // A pause given while the track loads is not always kept: asked again until
                // the page shows it.
                Late::Pause => {
                    quiet.again();
                    pressed |= attach::control(PROVIDER, Control::Pause).await.is_ok();
                }
                Late::Held | Late::Other => return,
            }
        }
        sleep(Duration::from_millis(100)).await;
    }
}

/// The Qobuz desktop app, through its page.
pub struct QobuzPlayer {
    tx: Arc<watch::Sender<Observation>>,
    rx: watch::Receiver<Observation>,
    looking: JoinHandle<()>,
    sought: Arc<Sought>,
    /// Where a load keeps its note about the mute it holds.
    notes: Option<PathBuf>,
    /// Counts the listener's mutes, so that an older watch ends when a newer one starts.
    mute_turn: Arc<AtomicU64>,
    late: LateWatch,
}

impl std::fmt::Debug for QobuzPlayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QobuzPlayer").field("observation", &*self.rx.borrow()).finish()
    }
}

impl Drop for QobuzPlayer {
    fn drop(&mut self) {
        self.looking.abort();
        if let Some(watch) = self.late.lock().unwrap_or_else(PoisonError::into_inner).take() {
            watch.abort();
        }
    }
}

impl QobuzPlayer {
    /// Starts watching the page. The app does not have to be open: the player is absent until
    /// its page answers. `notes` is the folder for the note a load keeps while it holds the
    /// app muted.
    pub fn start(notes: Option<PathBuf>) -> Self {
        let (tx, rx) = watch::channel(Observation::new(PlayerState::Absent));
        let tx = Arc::new(tx);
        let sought = Arc::new(Sought::default());
        let looking = tokio::spawn(look(Arc::clone(&tx), Arc::clone(&sought)));
        Self {
            tx,
            rx,
            looking,
            sought,
            notes,
            mute_turn: Arc::new(AtomicU64::new(0)),
            late: LateWatch::default(),
        }
    }

    /// Ends the watch over an earlier load. Its mute is off when this returns, so that the
    /// next one does not take it for the listener's.
    async fn end_late(&self) {
        let watch = self.late.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(watch) = watch {
            watch.abort();
            let _ = watch.await;
        }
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
async fn look(tx: Arc<watch::Sender<Observation>>, sought: Arc<Sought>) {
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
                (sought.due(at) || worth_publishing(&last, &seen, now)).then(|| Observation {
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
        // the request until it is seen paused. Without an answer in time the mute goes on, and
        // the track is watched for.
        self.end_late().await;
        let mut loading = Loading {
            quiet: Some(Quiet::begin(self.notes.clone())),
            wanted: request.id.clone(),
            late: Arc::clone(&self.late),
        };
        match attach::load(PROVIDER, &request.id, request.start_ms).await {
            Ok(_) => {}
            Err(AttachError::Closed | AttachError::Wrong(_)) => {
                loading.over();
                return Err(LoadError::Player("Qobuz is not open with its port".into()));
            }
            Err(AttachError::Timeout) => return Err(LoadError::Timeout),
            Err(AttachError::Refused(why)) if why.contains("cannot play") => {
                loading.over();
                return Err(LoadError::Unavailable(why));
            }
            Err(AttachError::Refused(why)) if why.contains("did not answer in time") => {
                return Err(LoadError::Timeout);
            }
            Err(error) => return Err(LoadError::Player(error.to_string())),
        }
        loading.again();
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
        loading.over();
        if let Verdict::Mismatch(why) = verdict {
            return Err(LoadError::Mismatch(why));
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
        self.end_late().await;
        attach::control(PROVIDER, Control::Play).await.map(|_| ()).map_err(refused)
    }

    async fn pause(&self) -> Result<(), CommandError> {
        attach::control(PROVIDER, Control::Pause).await.map(|_| ()).map_err(refused)
    }

    /// A paused track goes to the whole second nearest to `position_ms`, which is where the
    /// app puts it. A playing one is sent to the next whole second at the moment it ought to
    /// be there, so that it is at `position_ms` now to within a few milliseconds; that takes
    /// up to a second, in which the track plays on where it was.
    async fn seek(&self, position_ms: u32) -> Result<(), CommandError> {
        let asked = Instant::now();
        let (playing, length_ms) = {
            let now = self.rx.borrow();
            (
                now.state == PlayerState::Playing,
                now.track.as_ref().map_or(0, |track| track.duration_ms),
            )
        };
        let mut target = position_ms;
        if playing && let Some((second, wait)) = timed_seek(position_ms, length_ms) {
            tokio::time::sleep_until(asked + wait).await;
            target = second;
        }
        attach::control(PROVIDER, Control::Seek(target)).await.map_err(refused)?;
        self.shown(CONFIRM, |seen| seen.position_ms.is_some_and(|ms| ms.abs_diff(target) <= 1_500))
            .await
            .map(|_| self.sought.mark())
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
        self.end_late().await;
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
    fn a_track_that_comes_after_its_load_gave_up_is_paused() {
        let seen = |state: &str, id: &str| {
            read(PROVIDER, &json!({ "ok": true, "state": state, "id": id, "title": "Sweden" }))
        };
        // The track before it is still there, paused: the late one may still come.
        assert_eq!(late_step(&seen("paused", "1"), "2", false), Late::Wait);
        assert_eq!(late_step(&seen("buffering", "2"), "2", false), Late::Pause);
        assert_eq!(late_step(&seen("playing", "2"), "2", true), Late::Pause);
        assert_eq!(late_step(&seen("paused", "2"), "2", true), Late::Held);
        // The same track asked for again, held from before: not the late one yet.
        assert_eq!(late_step(&seen("paused", "2"), "2", false), Late::Wait);
        // The listener plays something else: heard, and left alone.
        assert_eq!(late_step(&seen("playing", "1"), "2", false), Late::Other);
    }

    #[test]
    fn a_seek_is_sent_as_the_next_whole_second_at_its_moment() {
        // 3374 ms now: 4000 is sent 606 ms from now, 20 ms before the track ought to be there.
        assert_eq!(timed_seek(3_374, 200_000), Some((4_000, Duration::from_millis(606))));
        // Too close to a whole second to be sent in time: the one after.
        assert_eq!(timed_seek(3_990, 200_000), Some((5_000, Duration::from_millis(990))));
        assert_eq!(timed_seek(3_980, 200_000), Some((4_000, Duration::ZERO)));
        assert_eq!(timed_seek(4_000, 200_000), Some((5_000, Duration::from_millis(980))));
        // A length that is not known does not stop it; the end of the track does.
        assert_eq!(timed_seek(3_374, 0), Some((4_000, Duration::from_millis(606))));
        assert_eq!(timed_seek(197_500, 200_000), None);
    }

    #[test]
    fn a_youtube_id_is_not_a_qobuz_track() {
        let answer =
            json!({ "ok": true, "state": "paused", "id": "5w3rRFWzjcM", "title": "Sweden" });
        assert!(read(PROVIDER, &answer).id.is_none());
    }
}
