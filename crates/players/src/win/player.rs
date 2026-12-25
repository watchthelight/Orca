// <wtl> project: orca | file: crates/players/src/win/player.rs | author: watchthelight </wtl>
//! The Spotify and TIDAL desktop players, observed and steered through the system media controls.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use orca_protocol::{Capability, PlayerState, ProviderKind};
use thiserror::Error;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, timeout};
use windows::Media::Control::GlobalSystemMediaTransportControlsSession as Session;

use super::discover::open_link;
use super::watch::{PageTrack, Shared, Wake, now_ms, run};
use super::{held, program, raw};
use crate::attach;
use crate::matching::{Verdict, valid_track_id, verify};
use crate::types::{
    CommandError, Expect, LoadError, LoadRequest, Loaded, Observation, ObservedTrack, Player,
};

/// Timeouts and tolerances. Every wait in this module is bounded by one of them.
#[derive(Debug, Clone, PartialEq)]
pub struct WinConfig {
    /// How often the safety-net poll looks, when no event came.
    pub poll_interval: Duration,
    /// How long a new track has to hold still before it is published.
    pub settle: Duration,
    /// The same when only the length changed, because the title may still be on its way.
    pub settle_inconsistent: Duration,
    /// One command to the media controls.
    pub command_timeout: Duration,
    /// From opening the link until the player plays something.
    pub link_timeout: Duration,
    /// How long a track that is not the wanted one has to stay after a link before the load
    /// gives up on it. The title and the length of a new track do not arrive together.
    pub mismatch_patience: Duration,
    /// One `next` press until the title changes.
    pub step_timeout: Duration,
    /// How long to wait for the player to report a seek.
    pub seek_readback: Duration,
    /// How often a seek is sent before giving up.
    pub seek_attempts: u32,
    /// Lengths may differ by this much and still be the same track.
    pub duration_tolerance_ms: u32,
    /// Mute the player's audio session while a track loads.
    pub mute_during_load: bool,
    /// A folder for the note that says a load holds the player muted. With it, a mute that
    /// outlives the process is taken off by `undo_leftover_mutes` or by the next load.
    pub mute_notes: Option<PathBuf>,
    /// Give the focus back to the window that had it before a load.
    pub restore_focus: bool,
}

impl Default for WinConfig {
    fn default() -> Self {
        Self {
            poll_interval: Duration::from_secs(2),
            settle: Duration::from_millis(100),
            settle_inconsistent: Duration::from_millis(600),
            command_timeout: Duration::from_secs(3),
            link_timeout: Duration::from_secs(10),
            mismatch_patience: Duration::from_millis(1_500),
            step_timeout: Duration::from_secs(4),
            seek_readback: Duration::from_millis(500),
            seek_attempts: 5,
            duration_tolerance_ms: 2_000,
            mute_during_load: true,
            mute_notes: None,
            restore_focus: true,
        }
    }
}

/// How many times each kind of event woke the watcher, since it started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WinStats {
    pub sessions_events: u64,
    pub media_events: u64,
    pub playback_events: u64,
    pub timeline_events: u64,
    pub passes: u64,
    /// Loads that went through the player's own page.
    pub page_loads: u64,
    /// Presses of play, pause, seek and volume that went through the player's own page.
    pub page_presses: u64,
}

/// A player's audio session in the Windows mixer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioState {
    pub volume: f32,
    pub muted: bool,
    /// The session is streaming.
    pub active: bool,
}

#[derive(Debug, Error)]
pub enum StartError {
    #[error("{0:?} is not a player this crate can watch")]
    Unsupported(ProviderKind),
}

/// The Spotify or TIDAL desktop player. Must be created inside a tokio runtime.
pub struct WinMediaPlayer {
    shared: Arc<Shared>,
    rx: watch::Receiver<Observation>,
    task: JoinHandle<()>,
    volume: VolumeTurn,
    /// Counts the listener's mutes, so that only the newest one keeps watching the mixer.
    mute_turn: Arc<AtomicU64>,
}

/// Volume moves for the player's page, one at a time and the newest first. A drag sends a
/// move every 80 ms, and each one opens its own connection to the page, so two can be under
/// way at once and finish in either order. Each move waits its turn and then sends whatever
/// level is newest by then, so the slider ends where the listener left it.
#[derive(Debug, Default)]
struct VolumeTurn {
    /// The newest level asked for, as the bits of an `f32`.
    wanted: AtomicU32,
    /// The media session and level the page last took, held while a move is sent.
    sent: tokio::sync::Mutex<Option<(u64, f32)>>,
}

/// What a move that has its turn sends: the newest level, unless the page already has it.
fn to_send(session: u64, newest: f32, sent: Option<(u64, f32)>) -> Option<f32> {
    (sent != Some((session, newest))).then_some(newest)
}

// TIDAL can acknowledge zero without moving. Use the same one-millisecond
// target on the first page request and any retries through Windows.
fn seek_target(provider: ProviderKind, ms: u32) -> u32 {
    if provider == ProviderKind::Tidal { ms.max(1) } else { ms }
}

impl std::fmt::Debug for WinMediaPlayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WinMediaPlayer")
            .field("provider", &self.shared.provider)
            .field("observation", &*self.rx.borrow())
            .finish_non_exhaustive()
    }
}

impl Drop for WinMediaPlayer {
    fn drop(&mut self) {
        // Ending the task drops the event registrations, which removes their handlers.
        self.task.abort();
    }
}

fn failed(error: windows::core::Error) -> CommandError {
    CommandError::Failed(error.to_string())
}

/// Mutes the player's audio sessions and puts the old state back, on every path out: `release`
/// when the load is over, and the drop when it is cut short. A process that is ended runs
/// neither, and for that case the guard keeps a note on disk while it holds the mute.
struct MuteGuard {
    program: &'static str,
    previous: HashMap<String, bool>,
    engaged: bool,
    last: Option<Instant>,
    notes: Option<PathBuf>,
    /// How many sessions the note on disk speaks for.
    noted: usize,
}

impl MuteGuard {
    fn new(program: &'static str, notes: Option<PathBuf>) -> Self {
        Self { program, previous: HashMap::new(), engaged: false, last: None, notes, noted: 0 }
    }

    /// Mutes every session of the player, including ones that appeared since the last call.
    /// Calls closer than 40 ms apart are skipped.
    fn engage(&mut self) {
        let now = Instant::now();
        if self.last.is_some_and(|last| now.duration_since(last) < Duration::from_millis(40)) {
            return;
        }
        self.last = Some(now);
        self.engaged = true;
        let _ = raw::mute(self.program, &mut self.previous);
        if let Some(folder) = &self.notes
            && self.previous.len() != self.noted
        {
            self.noted = self.previous.len();
            held::write(folder, self.program, self.previous.values().any(|muted| !muted));
        }
    }

    fn release(&mut self) {
        if self.engaged {
            self.engaged = false;
            let restored = raw::restore_mute(self.program, &self.previous);
            // A mute that could not be taken off keeps its note, for the next start.
            if let Some(folder) = &self.notes
                && restored.is_ok()
            {
                held::clear(folder, self.program);
            }
        }
    }
}

impl Drop for MuteGuard {
    fn drop(&mut self) {
        self.release();
    }
}

/// A load that ran out of time, with the stage it stopped at in the log: the page only shows
/// the kind of failure.
fn timed_out(provider: ProviderKind, stage: &str) -> LoadError {
    log::warn!(target: "orca::players", "{provider:?} load timed out at {stage}");
    LoadError::Timeout
}

impl WinMediaPlayer {
    /// Starts watching a player, with the default timeouts. Waits for the first look at the media
    /// controls, a few milliseconds.
    pub async fn start(provider: ProviderKind) -> Result<Self, StartError> {
        Self::start_with(provider, WinConfig::default()).await
    }

    pub async fn start_with(provider: ProviderKind, config: WinConfig) -> Result<Self, StartError> {
        if program(provider).is_none() {
            return Err(StartError::Unsupported(provider));
        }
        let (tx, rx) = watch::channel(Observation::new(PlayerState::Absent));
        let shared = Arc::new(Shared {
            provider,
            config,
            tx,
            session: Mutex::new(None),
            caps: Mutex::new(Vec::new()),
            wake: Arc::new(Wake::default()),
            page_track: Mutex::new(None),
            start_level: Mutex::new(None),
        });
        let (ready_tx, ready_rx) = oneshot::channel();
        let task = tokio::spawn(run(Arc::clone(&shared), ready_tx));
        let _ = timeout(Duration::from_secs(3), ready_rx).await;
        Ok(Self {
            shared,
            rx,
            task,
            volume: VolumeTurn::default(),
            mute_turn: Arc::new(AtomicU64::new(0)),
        })
    }

    /// What woke the watcher, since it started.
    pub fn stats(&self) -> WinStats {
        let wake = &self.shared.wake;
        WinStats {
            sessions_events: wake.sessions.load(Ordering::Relaxed),
            media_events: wake.media.load(Ordering::Relaxed),
            playback_events: wake.playback.load(Ordering::Relaxed),
            timeline_events: wake.timeline.load(Ordering::Relaxed),
            passes: wake.passes.load(Ordering::Relaxed),
            page_loads: wake.page_loads.load(Ordering::Relaxed),
            page_presses: wake.page_presses.load(Ordering::Relaxed),
        }
    }

    /// Why the player's page last could not load a track, although its port was open. The load
    /// went through the link then.
    pub fn page_miss(&self) -> Option<String> {
        self.shared.wake.page_miss.lock().ok().and_then(|miss| miss.clone())
    }

    /// The player's audio session in the Windows mixer. `None` when it has none on the default
    /// playback device, for example when the player is closed.
    pub fn audio_state(&self) -> Option<AudioState> {
        let program = program(self.shared.provider)?;
        let sessions = raw::audio_sessions(program).ok()?;
        let first = sessions.first()?;
        Some(AudioState {
            volume: first.volume,
            muted: sessions.iter().all(|s| s.muted),
            active: sessions.iter().any(|s| s.active),
        })
    }

    fn program(&self) -> &'static str {
        program(self.shared.provider).unwrap_or_default()
    }

    fn levels(&self) -> PlayerLevels {
        PlayerLevels { program: self.program(), provider: self.shared.provider }
    }

    fn session(&self) -> Result<Session, CommandError> {
        self.shared.session().ok_or(CommandError::NoPlayer)
    }

    /// One command to the media controls. Accepted means the player said yes, not that it is done.
    async fn command(&self, session: &Session, what: Control) -> Result<(), CommandError> {
        let operation = match what {
            Control::Play => session.TryPlayAsync(),
            Control::Pause => session.TryPauseAsync(),
            Control::Next => session.TrySkipNextAsync(),
        }
        .map_err(failed)?;
        let accepted = timeout(self.shared.config.command_timeout, operation)
            .await
            .map_err(|_| CommandError::Timeout)?
            .map_err(failed)?;
        if accepted {
            Ok(())
        } else {
            Err(CommandError::Rejected(format!("{what:?} was not accepted")))
        }
    }

    /// Waits until `pick` finds something in the observation, or the deadline passes. Keeps the
    /// player muted while it waits.
    async fn wait_for<T>(
        &self,
        rx: &mut watch::Receiver<Observation>,
        guard: Option<&mut MuteGuard>,
        deadline: Instant,
        mut pick: impl FnMut(&Observation) -> Option<T>,
    ) -> Option<T> {
        let mut guard = guard;
        loop {
            let hit = pick(&rx.borrow_and_update());
            if hit.is_some() {
                return hit;
            }
            if let Some(guard) = guard.as_deref_mut() {
                guard.engage();
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let _ = timeout((deadline - now).min(Duration::from_millis(50)), rx.changed()).await;
        }
    }

    /// Presses one of the player's own controls through its page (decision 0011). `None` when
    /// the page is closed or could not do it: the caller then uses the Windows media controls or
    /// the Windows mixer. A page that did not answer is not asked again until the next track
    /// load, so that a player without its port costs a press no time.
    async fn by_page(&self, what: attach::Control) -> Option<Option<f32>> {
        self.press_page(what).await.ok()
    }

    /// The same, with what went wrong.
    async fn press_page(&self, what: attach::Control) -> Result<Option<f32>, attach::AttachError> {
        let wake = &self.shared.wake;
        if wake.page.closed(now_ms()) {
            return Err(attach::AttachError::Closed);
        }
        match attach::control(self.shared.provider, what).await {
            Ok(level) => {
                wake.page.open();
                if what != attach::Control::Level {
                    wake.page_presses.fetch_add(1, Ordering::Relaxed);
                }
                Ok(level)
            }
            Err(attach::AttachError::Closed) => {
                wake.page.close(now_ms());
                Err(attach::AttachError::Closed)
            }
            Err(error) => {
                // The page is there and could not do this one: it was slow, said no, or has no
                // track. The next press asks it again.
                #[cfg(debug_assertions)]
                eprintln!("orca: {:?} page did not do {what:?}: {error}", self.shared.provider);
                Err(error)
            }
        }
    }

    /// Seeks and reads the position back ([`seek_confirmed`]).
    async fn seek_confirmed(&self, session: &Session, target_ms: u32) -> Result<u32, CommandError> {
        seek_confirmed(&SeekKeys { player: self, session }, self.rx.clone(), target_ms).await
    }

    /// Gives the focus back to `before`. The player takes it when its window opens and can take
    /// it again a moment later, so this looks again a few times before it reports.
    async fn restore_focus(before: isize) -> Option<bool> {
        if before == 0 {
            return None;
        }
        for _ in 0..6 {
            if raw::foreground_window() != before {
                raw::focus_window(before);
            }
            sleep(Duration::from_millis(120)).await;
            if raw::foreground_window() == before {
                return Some(true);
            }
        }
        Some(raw::foreground_window() == before)
    }

    /// Loads the track through the player's own page. `None` when the player runs without its
    /// debugging port or the page could not do it: the caller then opens the link.
    async fn load_by_page(
        &self,
        request: &LoadRequest,
        rx: &mut watch::Receiver<Observation>,
        guard: &mut MuteGuard,
        base: &Observation,
        wanted: &impl Fn(&ObservedTrack) -> Verdict,
    ) -> Option<ObservedTrack> {
        let provider = self.shared.provider;
        // Spotify already holds the track: loading it again would race the seek that follows.
        if provider == ProviderKind::Spotify
            && base.state == PlayerState::Paused
            && let Some(track) = base.track.as_ref()
            && wanted(track).is_wanted()
            && attach::reachable(provider).await
        {
            self.shared.wake.page_loads.fetch_add(1, Ordering::Relaxed);
            self.shared.wake.page.open();
            self.shared.set_page_track(Some(PageTrack::as_shown(track)));
            return Some(track.clone());
        }
        let missed = |why: String| {
            // A development build says so where a test can read it.
            #[cfg(debug_assertions)]
            eprintln!("orca: {provider:?} page did not load {}: {why}", request.id);
            if let Ok(mut miss) = self.shared.wake.page_miss.lock() {
                *miss = Some(why);
            }
        };
        let length = match attach::load(provider, &request.id, request.start_ms).await {
            Ok(length) => {
                self.shared.wake.page.open();
                length
            }
            Err(attach::AttachError::Closed) => {
                self.shared.wake.page.close(now_ms());
                #[cfg(debug_assertions)]
                eprintln!("orca: {provider:?} page is closed, {} goes by link", request.id);
                return None;
            }
            Err(error) => {
                missed(error.to_string());
                return None;
            }
        };
        // Where the page names the length, the page is believed over Windows: TIDAL can leave
        // the length of the track before in the media controls until this one plays.
        let by_name = Expect { duration_ms: 0, ..request.expect.clone() };
        let tolerance = self.shared.config.duration_tolerance_ms;
        let fits = |track: &ObservedTrack| match length {
            Some(ms) => {
                verify(&by_name, track, tolerance).is_wanted()
                    && verify(
                        &request.expect,
                        &ObservedTrack { duration_ms: ms, ..track.clone() },
                        tolerance,
                    )
                    .is_wanted()
            }
            None => wanted(track).is_wanted(),
        };
        let deadline = Instant::now() + self.shared.config.link_timeout / 2;
        let landed = self
            .wait_for(rx, Some(guard), deadline, |o| {
                if o.state == PlayerState::Playing {
                    return None;
                }
                o.track.as_ref().filter(|track| fits(track)).cloned()
            })
            .await;
        let Some(mut landed) = landed else {
            missed("the page took the track, and the media controls did not show it".into());
            return None;
        };
        if let Some(ms) = length {
            // The media controls go on showing the old length for a while. What is published
            // of this track from here on carries the page's length, like the answer does.
            self.shared.set_page_track(Some(PageTrack {
                title: landed.title.clone(),
                artists: landed.artists.clone(),
                shown_ms: landed.duration_ms,
                ms,
                old_position: None,
            }));
            landed.duration_ms = ms;
        } else {
            self.shared.set_page_track(Some(PageTrack::as_shown(&landed)));
        }
        self.shared.wake.page_loads.fetch_add(1, Ordering::Relaxed);
        Some(landed)
    }

    async fn load_inner(
        &self,
        request: &LoadRequest,
        guard: &mut MuteGuard,
        started: Instant,
        windows: Windows<'_>,
    ) -> Result<Loaded, LoadError> {
        let config = &self.shared.config;
        let provider = self.shared.provider;
        let session = self.session().map_err(|_| {
            LoadError::Player("the player is not running, or has no media session".into())
        })?;
        let tolerance = config.duration_tolerance_ms;
        let wanted = |track: &ObservedTrack| verify(&request.expect, track, tolerance);
        let mut rx = self.rx.clone();

        if config.mute_during_load {
            guard.engage();
        }

        // Pause first, so that "playing" below can only mean the link took effect.
        if rx.borrow().state == PlayerState::Playing {
            let _ = self.command(&session, Control::Pause).await;
            self.wait_for(
                &mut rx,
                Some(&mut *guard),
                Instant::now() + Duration::from_secs(2),
                |o| (o.state != PlayerState::Playing).then_some(()),
            )
            .await;
        }
        self.shared.set_page_track(None);
        let base = rx.borrow_and_update().clone();

        // First choice: the player's own page loads the track, paused. Nothing plays on the way
        // and no album is walked. A player without the port, or a page that cannot do it, is
        // loaded through its link as before.
        let by_page = self.load_by_page(request, &mut rx, guard, &base, &wanted).await;
        let through_page = by_page.is_some();
        if !through_page {
            log::info!(target: "orca::players", "{provider:?}: the page did not load {}, the link does", request.id);
        }
        let landed: ObservedTrack = if let Some(track) = by_page {
            track
        } else {
            let link = match provider {
                ProviderKind::Spotify => format!("spotify:track:{}", request.id),
                _ => format!("tidal://track/{}?play=true", request.id),
            };
            // Something new is playing: a publication after the link, in the playing state, that is
            // not the track the player held before (or whose position was stamped after the link).
            let fresh = |o: &Observation, link_sent: Instant| -> Option<ObservedTrack> {
                if o.changed <= base.changed || o.state != PlayerState::Playing {
                    return None;
                }
                let track = o.track.as_ref()?;
                let stamped_after = o.position.is_some_and(|p| p.at >= link_sent);
                (Some(track) != base.track.as_ref() || stamped_after).then(|| track.clone())
            };
            // What a publication after the link means. Spotify starts the exact track, so a
            // different new track is a mismatch and the old track still showing is not. Spotify
            // also changes the title and the length in separate publications, up to 360 ms apart
            // (docs/research/provider-capabilities.md), so for a moment it shows a track that is
            // neither the old one nor the new one. The watcher holds such a track back for a
            // moment, and that was not always long enough: in a live run on 2026-12-12 a load
            // ended on it. A track that looks wrong is therefore taken for wrong only once it has
            // looked wrong for a while. TIDAL starts the album, so any new track is the first step
            // of the walk.
            let mut wrong_since: Option<Instant> = None;
            let mut first_stage =
                |o: &Observation, link_sent: Instant| -> Option<Result<ObservedTrack, String>> {
                    let track = fresh(o, link_sent)?;
                    if provider != ProviderKind::Spotify {
                        return Some(Ok(track));
                    }
                    match wanted(&track) {
                        Verdict::Mismatch(_) if Some(&track) == base.track.as_ref() => None,
                        Verdict::Mismatch(why) => {
                            let since = *wrong_since.get_or_insert_with(Instant::now);
                            (since.elapsed() >= config.mismatch_patience).then_some(Err(why))
                        }
                        _ => Some(Ok(track)),
                    }
                };
            // The player answers a link by bringing its window up and taking the focus, also from
            // the taskbar and from the notification area. From here to the end of the link's part
            // the window is put back the moment it comes up.
            let _keeper = config
                .restore_focus
                .then(|| WindowKeeper::start(windows.stood.to_vec(), windows.foreground));
            // Open the link, and once more if nothing happens in the first half of the time: a link
            // handed to a player that is busy can get lost.
            let mut first = None;
            for _ in 0..2 {
                let link_sent = Instant::now();
                open_link(&link).await.map_err(|error| LoadError::Player(error.to_string()))?;
                let deadline = link_sent + config.link_timeout / 2;
                first = self
                    .wait_for(&mut rx, Some(&mut *guard), deadline, |o| first_stage(o, link_sent))
                    .await;
                if first.is_some() {
                    break;
                }
            }
            let first =
                first.ok_or_else(|| timed_out(provider, "link"))?.map_err(LoadError::Mismatch)?;

            if provider == ProviderKind::Spotify {
                first
            } else {
                // Walk forward from the album's first item.
                let mut current = first;
                if request.steps > 0 && wanted(&current).is_wanted() {
                    return Err(LoadError::Mismatch(format!(
                        "the album started at the wanted track, {} presses were expected",
                        request.steps
                    )));
                }
                for step in 1..=request.steps {
                    let previous = current.clone();
                    self.command(&session, Control::Next)
                        .await
                        .map_err(|error| LoadError::Player(format!("next: {error}")))?;
                    let deadline = Instant::now() + config.step_timeout;
                    current = self
                        .wait_for(&mut rx, Some(&mut *guard), deadline, |o| {
                            if o.state != PlayerState::Playing {
                                return None;
                            }
                            o.track.as_ref().filter(|t| **t != previous).cloned()
                        })
                        .await
                        .ok_or_else(|| timed_out(provider, "album step"))?;
                    if step < request.steps && wanted(&current).is_wanted() {
                        return Err(LoadError::Mismatch(format!(
                            "reached the wanted track after {step} of {} presses; shuffle may be on",
                            request.steps
                        )));
                    }
                }
                if let Verdict::Mismatch(why) = wanted(&current) {
                    return Err(LoadError::Mismatch(format!(
                        "after {} presses the player is on a different track ({why}); shuffle may be on",
                        request.steps
                    )));
                }
                current
            }
        };
        let preview = wanted(&landed) == Verdict::Preview;

        // Hold it: pause, then seek. A track the page loaded is paused already.
        if !(through_page && rx.borrow().state == PlayerState::Paused) {
            self.command(&session, Control::Pause)
                .await
                .map_err(|error| LoadError::Player(format!("pause: {error}")))?;
        }
        let deadline = Instant::now() + config.command_timeout;
        self.wait_for(&mut rx, Some(&mut *guard), deadline, |o| {
            (o.state == PlayerState::Paused).then_some(())
        })
        .await
        .ok_or_else(|| timed_out(provider, "pause after landing"))?;
        let mut target = request.start_ms;
        if landed.duration_ms > 0 {
            // A preview is shorter than the track. Stay inside it.
            let limit =
                if preview { landed.duration_ms.saturating_sub(1_000) } else { landed.duration_ms };
            target = target.min(limit);
        }
        let position_ms = if through_page && provider == ProviderKind::Tidal {
            // The page moved it there. TIDAL publishes no position for a track that has not
            // played yet, so there is nothing to read back: it starts there on play (measured
            // on 2026-12-12, docs/research/provider-capabilities.md).
            target
        } else {
            self.seek_confirmed(&session, target).await.map_err(|error| match error {
                CommandError::Timeout => timed_out(provider, "seek"),
                other => LoadError::Player(format!("seek: {other}")),
            })?
        };
        if self.rx.borrow().state == PlayerState::Playing {
            return Err(LoadError::Player("the player started playing again".into()));
        }
        Ok(Loaded {
            took: started.elapsed(),
            track: landed,
            preview,
            position_ms,
            focus_restored: None,
        })
    }
}

/// A position stamped this long before a seek was pressed can still come from it: the stamp is
/// on the wall clock, whose steps are up to 16 ms.
const STAMP_SLACK: Duration = Duration::from_millis(20);
/// How far a running player may be from where a seek put it and still have done that seek.
const PLAYING_TOLERANCE_MS: u32 = 250;
const PAUSED_TOLERANCE_MS: u32 = 100;
/// The same for a paused player whose position is taken without a new report.
const THERE_MS: u32 = 20;
/// Tries after which a paused player that reports nothing is taken at its page's word.
const SILENT_TRIES: u32 = 2;

/// What became of a seek given to the player's page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pressed {
    Yes,
    No,
    /// The page did not answer in time. It may have done it.
    Unknown,
}

/// The ways a seek reaches a player.
trait Seeks: Sync {
    fn provider(&self) -> ProviderKind;
    fn config(&self) -> &WinConfig;
    /// Asks the player's own page.
    fn by_page(&self, wire_ms: u32) -> impl Future<Output = Pressed> + Send;
    /// Asks through the media controls. False when they refused.
    fn by_controls(&self, wire_ms: u32) -> impl Future<Output = Result<bool, CommandError>> + Send;
    /// The player still has the media session the seek began with.
    fn same_session(&self) -> bool;
}

struct SeekKeys<'a> {
    player: &'a WinMediaPlayer,
    session: &'a Session,
}

impl Seeks for SeekKeys<'_> {
    fn provider(&self) -> ProviderKind {
        self.player.shared.provider
    }

    fn config(&self) -> &WinConfig {
        &self.player.shared.config
    }

    async fn by_page(&self, wire_ms: u32) -> Pressed {
        match self.player.press_page(attach::Control::Seek(wire_ms)).await {
            Ok(_) => Pressed::Yes,
            Err(attach::AttachError::Timeout) => Pressed::Unknown,
            Err(_) => Pressed::No,
        }
    }

    async fn by_controls(&self, wire_ms: u32) -> Result<bool, CommandError> {
        let operation = self
            .session
            .TryChangePlaybackPositionAsync(i64::from(wire_ms) * 10_000)
            .map_err(failed)?;
        timeout(self.config().command_timeout, operation)
            .await
            .map_err(|_| CommandError::Timeout)?
            .map_err(failed)
    }

    fn same_session(&self) -> bool {
        self.player.shared.session().as_ref() == Some(self.session)
    }
}

/// What a report says about a seek to `target_ms` that was pressed at `pressed`: the position,
/// if the player did the seek. The player moves at some time between the press and the report,
/// so one that runs may have played on for as long as that.
fn lands(seen: &Observation, target_ms: u32, pressed: Instant) -> Option<u32> {
    let position = seen.position?;
    // A report from before the seek says nothing about it.
    if position.at + STAMP_SLACK < pressed {
        return None;
    }
    let (tolerance, ran) = if seen.state == PlayerState::Playing {
        let ran = position.at.saturating_duration_since(pressed).as_millis();
        (PLAYING_TOLERANCE_MS, u32::try_from(ran).unwrap_or(u32::MAX))
    } else {
        (PAUSED_TOLERANCE_MS, 0)
    };
    let least = target_ms.saturating_sub(tolerance);
    let most = target_ms.saturating_add(ran).saturating_add(tolerance);
    (least..=most).contains(&position.ms).then_some(position.ms)
}

/// Seeks and reads the position back. Returns the position that was read back.
///
/// A seek sent right after a track change can be accepted and lost, so a paused player is asked
/// again a bounded number of times, which nobody hears. A running player that took a seek is
/// never sent the same one again: until 2026-12-25 a page that answered more than 40 ms after
/// the player had published had its report thrown away, and the same half second was played up
/// to five times. Such a seek ends with [`CommandError::Timeout`]. A running player that
/// refused is asked again for the place it should have reached by then.
async fn seek_confirmed(
    seeks: &impl Seeks,
    mut rx: watch::Receiver<Observation>,
    target_ms: u32,
) -> Result<u32, CommandError> {
    let config = seeks.config();
    let provider = seeks.provider();
    let there = |seen: &Observation| {
        seen.position
            .filter(|position| position.ms.abs_diff(target_ms) <= THERE_MS)
            .map(|position| position.ms)
            .filter(|_| seen.state == PlayerState::Paused)
    };
    if target_ms != 0
        && let Some(ms) = there(&rx.borrow_and_update())
    {
        // Already there. The player would not publish anything new.
        return Ok(ms);
    }
    let began = Instant::now();
    let ran = rx.borrow().state == PlayerState::Playing;
    // A running player shows `Loading` for a moment when its track's length changes. It plays on.
    let runs =
        |state: PlayerState| state == PlayerState::Playing || (ran && state != PlayerState::Paused);
    let aim = |state: PlayerState| {
        let late = u32::try_from(began.elapsed().as_millis()).unwrap_or(u32::MAX);
        if runs(state) { target_ms.saturating_add(late) } else { target_ms }
    };
    let mut by_page = false;
    let mut last = CommandError::Timeout;
    for attempt in 0..config.seek_attempts.max(1) {
        // The first try goes to the player's own seek. A later one, and a player without its
        // page, go through the media controls.
        let mut pressed = Instant::now();
        let mut aim_ms = aim(rx.borrow().state);
        let answer = if attempt == 0 {
            seeks.by_page(seek_target(provider, aim_ms)).await
        } else {
            Pressed::No
        };
        let page = answer == Pressed::Yes;
        // A running player whose page may have done it is not sent a second seek.
        let taken = page || (answer == Pressed::Unknown && runs(rx.borrow().state));
        if !taken {
            // The page took its time to say no.
            pressed = Instant::now();
            aim_ms = aim(rx.borrow().state);
            if !seeks.by_controls(seek_target(provider, aim_ms)).await? {
                last = CommandError::Rejected("the seek was not accepted".into());
                sleep(Duration::from_millis(100)).await;
                continue;
            }
        }
        by_page |= page;
        let deadline = Instant::now() + config.seek_readback;
        let read_back = loop {
            let hit = {
                let seen = rx.borrow_and_update();
                // The page did the seek and the player stands where it was sent: it was there
                // already, and has nothing new to publish.
                lands(&seen, aim_ms, pressed).or_else(|| there(&seen).filter(|_| page))
            };
            let now = Instant::now();
            if hit.is_some() || now >= deadline {
                break hit;
            }
            let _ = timeout((deadline - now).min(Duration::from_millis(50)), rx.changed()).await;
        };
        // A restarted player can publish the same position for another track.
        if !seeks.same_session() {
            return Err(CommandError::NoPlayer);
        }
        if let Some(ms) = read_back {
            return Ok(ms);
        }
        let seen = rx.borrow().clone();
        log::info!(
            target: "orca::players",
            "{provider:?} seek to {aim_ms} ms not read back after {} ms (try {}, page {page}, {:?}, shows {:?})",
            pressed.elapsed().as_millis(),
            attempt + 1,
            seen.state,
            seen.position.map(|position| (position.ms, position.at.elapsed().as_millis())),
        );
        if runs(seen.state) {
            return Err(CommandError::Timeout);
        }
        // A track the page loaded and that has not played yet has no position in the media
        // controls: Spotify publishes none until it plays (seen in a live Pod on 2026-12-14, a
        // seek to 0 waited 2.5 s for a position that never came), or leaves the one of the
        // track before. The page did the seek and the player is paused, so its word is the one
        // to take, as for TIDAL in `load_inner`. A report from after the seek that says
        // otherwise is not overruled.
        let silent = seen.position.is_none_or(|position| position.at + STAMP_SLACK < began);
        let enough = seen.position.is_none() || attempt + 1 >= SILENT_TRIES;
        if by_page && silent && enough && seen.state == PlayerState::Paused {
            log::info!(target: "orca::players", "{provider:?} published nothing: its page's word is taken");
            return Ok(target_ms);
        }
        last = CommandError::Timeout;
    }
    Err(last)
}

#[derive(Debug, Clone, Copy)]
enum Control {
    Play,
    Pause,
    Next,
}

/// How long after a load the level chosen in Orca is watched over.
const LEVEL_WATCH: Duration = Duration::from_secs(2);

/// TIDAL 2.48 writes its own level into the mixer a moment after it took a track (measured on
/// 2026-12-13 with `live load tidal ... --volume 0.01`: 0.01 before the load, 0.16 after it).
/// For a short while after a load the level chosen in Orca is put back when the mixer shows
/// another one. Where Orca set no level, the player's own stays.
fn keep_level(program: &'static str, wake: Arc<Wake>) {
    if wake.volume.lock().is_ok_and(|level| level.is_none()) {
        return;
    }
    tokio::spawn(async move {
        let until = Instant::now() + LEVEL_WATCH;
        while Instant::now() < until {
            let Some(level) = wake.volume.lock().ok().and_then(|level| *level) else {
                return;
            };
            let moved = raw::audio_sessions(program)
                .is_ok_and(|all| all.iter().any(|one| (one.volume - level).abs() > 0.004));
            if moved {
                let _ = raw::set_volume(program, level);
            }
            sleep(Duration::from_millis(40)).await;
        }
    });
}

/// How long after a TIDAL load the level it settled on is watched, at most.
const SETTLED_WATCH: Duration = Duration::from_secs(10);
/// How long after the track began to play the watch goes on.
const SETTLED_AFTER_PLAY: Duration = Duration::from_secs(3);
/// A rise above the settled level that counts as a jump, not a rounding difference.
const SETTLED_RISE: f32 = 0.02;

/// A mixer level below this counts as none: the log shows it as 0.000.
const NO_LEVEL: f32 = 0.0005;
/// How long a held first play waits, at most, for TIDAL to name its own level.
const OWN_LEVEL_WAIT: Duration = Duration::from_millis(500);

/// What the two watches over a player's level read and write.
trait Levels: Send + Sync + 'static {
    /// The highest mixer level of the player's sessions.
    fn loudest(&self) -> Option<f32>;
    /// Writes a level to every session of the player.
    fn put(&self, level: f32);
    /// The level of the player's own slider, where the slider is what writes the mixer.
    fn own(&self) -> impl Future<Output = Option<f32>> + Send;
}

/// The player's sessions in the Windows mixer, and TIDAL's slider through its page.
struct PlayerLevels {
    program: &'static str,
    provider: ProviderKind,
}

impl Levels for PlayerLevels {
    fn loudest(&self) -> Option<f32> {
        raw::audio_sessions(self.program).ok()?.iter().map(|one| one.volume).reduce(f32::max)
    }

    fn put(&self, level: f32) {
        let _ = raw::set_volume(self.program, level);
    }

    async fn own(&self) -> Option<f32> {
        // Only TIDAL writes its slider into the mixer. For another player a mixer level of 0
        // is the listener's and stays.
        if self.provider != ProviderKind::Tidal {
            return None;
        }
        attach::control(self.provider, attach::Control::Level).await.ok().flatten()
    }
}

/// The level to keep after a load that found the mixer at `mixer`. A TIDAL that was just
/// started has its session at 0 until its first track, whatever its slider says, and a load
/// can be over before TIDAL writes a level (2026-12-22: 31 ms before). That 0 is not the
/// listener's level, so the slider's is kept in its place. With the slider at 0 too, or not
/// known, 0 stays.
fn level_to_keep(mixer: f32, own: Option<f32>) -> f32 {
    match own {
        Some(own) if mixer < NO_LEVEL && own > 0.0 => own,
        _ => mixer,
    }
}

/// The owner heard TIDAL start a track loud and then drop to his level (2026-12-13), with the
/// volume going through TIDAL's own slider, where `keep_level` does nothing. TIDAL writes the
/// mixer level of its own slider while it takes a track, and the load holds the mute through
/// that. What it does later was not seen in a muted test. So the level TIDAL settled on during
/// the load is kept: until shortly after the track began to play, a mixer level above it, or
/// a new session that starts above it, is put back down. A change of TIDAL's own slider in the
/// meantime ends the watch, so a move by the person is never undone.
async fn keep_settled(levels: impl Levels, settled: f32, mut rx: watch::Receiver<Observation>) {
    let mut own = levels.own().await;
    let mut target = level_to_keep(settled, own);
    log::info!(
        target: "orca::players",
        "tidal load settled at mixer {settled:.3}, own {own:?}; keeping {target:.3}"
    );
    let until = Instant::now() + SETTLED_WATCH;
    let mut playing_since: Option<Instant> = None;
    while Instant::now() < until {
        if rx.borrow_and_update().state == PlayerState::Playing {
            let since = *playing_since.get_or_insert_with(Instant::now);
            if since.elapsed() > SETTLED_AFTER_PLAY {
                return;
            }
        }
        if let Some(high) = levels.loudest().filter(|level| *level > target + SETTLED_RISE) {
            let now_own = levels.own().await;
            if own.is_some() && now_own != own {
                log::info!(target: "orca::players", "tidal own level moved to {now_own:?}; watch ends");
                return;
            }
            // The page did not answer before and does now.
            if own.is_none() {
                own = now_own;
                target = level_to_keep(settled, own);
            }
            if high > target + SETTLED_RISE {
                levels.put(target);
                log::warn!(
                    target: "orca::players",
                    "tidal mixer rose to {high:.3} after a load; put back to {target:.3}"
                );
            }
        }
        sleep(Duration::from_millis(20)).await;
    }
}

/// How long a first play waits, at most, for the player to play at its level.
const START_HOLD: Duration = Duration::from_millis(1500);
/// How long the player plays, muted, before the level counts: it raises the level as it starts.
const START_PLAYING: Duration = Duration::from_millis(200);
/// How many looks in a row the level has to hold before the mute comes off.
const START_STEADY: u32 = 3;
/// How often the level is looked at while the first play is held.
const START_LOOK: Duration = Duration::from_millis(20);

/// The mixer level a loaded track has to start at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum StartLevel {
    /// The level chosen in Orca. It is kept as it is, 0 too.
    Chosen(f32),
    /// The highest level the player's sessions had after the load.
    Settled(f32),
}

/// The level a loaded track has to start at, or `None` when there is nothing to hold: the
/// level chosen in Orca, or else the one the mixer showed after the load.
fn start_level(chosen: Option<f32>, settled: Option<f32>) -> Option<StartLevel> {
    chosen.map(StartLevel::Chosen).or(settled.map(StartLevel::Settled))
}

/// What a held first play does after one look at the player.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Start {
    /// Keep the mute and look again.
    Hold,
    /// The player raised its level: put it back to this and look again.
    PutBack(f32),
    /// The player plays at its level: the mute comes off.
    Release,
}

/// Decides one look: `playing_for` is how long the player has said it plays, `loudest` the
/// highest level of its sessions, and `steady` how many looks in a row found the level right.
fn start_step(
    target: f32,
    playing_for: Option<Duration>,
    loudest: Option<f32>,
    steady: &mut u32,
) -> Start {
    let Some(loudest) = loudest.filter(|level| level.is_finite()) else {
        *steady = 0;
        return Start::Hold;
    };
    if loudest > target + SETTLED_RISE {
        *steady = 0;
        return Start::PutBack(target);
    }
    let Some(playing_for) = playing_for else {
        *steady = 0;
        return Start::Hold;
    };
    *steady += 1;
    if playing_for >= START_PLAYING && *steady >= START_STEADY {
        Start::Release
    } else {
        Start::Hold
    }
}

/// Holds the first play of a loaded track muted until the player plays at `target`, putting
/// the level back whenever the player raises it. Gives up after `START_HOLD`; the mute
/// comes off either way. Runs on its own task.
async fn start_at(
    levels: impl Levels,
    mut rx: watch::Receiver<Observation>,
    start: StartLevel,
    mut guard: MuteGuard,
) {
    let until = Instant::now() + START_HOLD;
    let target = match start {
        // The player was asked to play already: nothing waits for this but the mute.
        StartLevel::Settled(mixer) if mixer < NO_LEVEL => {
            let mut own = std::pin::pin!(timeout(OWN_LEVEL_WAIT, levels.own()));
            loop {
                // A session that appears in the meantime is muted too.
                guard.engage();
                if let Ok(own) = timeout(START_LOOK, &mut own).await {
                    break level_to_keep(mixer, own.ok().flatten());
                }
            }
        }
        StartLevel::Chosen(level) | StartLevel::Settled(level) => level,
    };
    let mut playing_since: Option<Instant> = None;
    let mut steady = 0;
    let mut put_back = 0u32;
    while Instant::now() < until {
        // A session that appeared since is muted too.
        guard.engage();
        if rx.borrow_and_update().state == PlayerState::Playing {
            playing_since.get_or_insert_with(Instant::now);
        } else {
            playing_since = None;
        }
        let playing_for = playing_since.map(|since| since.elapsed());
        match start_step(target, playing_for, levels.loudest(), &mut steady) {
            Start::Hold => {}
            Start::PutBack(level) => {
                put_back += 1;
                levels.put(level);
            }
            Start::Release => {
                log::info!(
                    target: "orca::players",
                    "first play held muted until level {target:.3}, put back {put_back} times"
                );
                guard.release();
                return;
            }
        }
        sleep(START_LOOK).await;
    }
    log::warn!(target: "orca::players", "first play: level {target:.3} not steady in time");
    guard.release();
}

#[async_trait]
impl Player for WinMediaPlayer {
    fn provider(&self) -> ProviderKind {
        self.shared.provider
    }

    fn capabilities(&self) -> Vec<Capability> {
        if self.shared.session().is_none() {
            return Vec::new();
        }
        self.shared.caps.lock().map(|caps| caps.clone()).unwrap_or_default()
    }

    fn observe(&self) -> Observation {
        self.rx.borrow().clone()
    }

    fn watch(&self) -> watch::Receiver<Observation> {
        self.rx.clone()
    }

    async fn load(&self, request: &LoadRequest) -> Result<Loaded, LoadError> {
        let started = Instant::now();
        let config = &self.shared.config;
        // Nothing is opened for an id that is not one.
        if !valid_track_id(self.shared.provider, &request.id) {
            return Err(LoadError::Unavailable(format!("{:?} is not a track id", request.id)));
        }
        let before = raw::foreground_window();
        // Windows of the player that are out of sight now. Opening a link brings them up.
        let stood = out_of_sight(self.program());
        // A mute that an earlier run left behind comes off first, so that the guard does not
        // take it for the state to put back.
        if let Some(folder) = &config.mute_notes {
            held::undo(folder, self.program());
        }
        let mut guard = MuteGuard::new(self.program(), config.mute_notes.clone());
        let total = config.link_timeout
            + Duration::from_secs(10)
            + config.step_timeout.saturating_mul(request.steps);
        let windows = Windows { stood: &stood, foreground: before };
        let mut result =
            match timeout(total, self.load_inner(request, &mut guard, started, windows)).await {
                Ok(result) => result,
                Err(_) => Err(timed_out(self.shared.provider, "the whole load")),
            };
        // A failed load must not leave the player making sound when the mute comes off.
        if result.is_err()
            && let Ok(session) = self.session()
        {
            let _ = self.command(&session, Control::Pause).await;
            // Stay muted until the player reports that it stopped.
            let mut rx = self.rx.clone();
            let deadline = Instant::now() + Duration::from_secs(2);
            self.wait_for(&mut rx, Some(&mut guard), deadline, |o| {
                (o.state != PlayerState::Playing).then_some(())
            })
            .await;
        }
        // The level the track has to start at: the one chosen in Orca, or else the one the
        // player settled on during the load. Read once for both watches, while the mute holds,
        // so that they start from the level TIDAL wrote during the load and not from one a
        // moment later.
        let chosen = self.shared.wake.volume.lock().ok().and_then(|level| *level);
        let settled = if result.is_ok() { self.levels().loudest() } else { None };
        if self.shared.provider == ProviderKind::Tidal
            && chosen.is_none()
            && let Some(settled) = settled
        {
            tokio::spawn(keep_settled(self.levels(), settled, self.rx.clone()));
        }
        let start = if result.is_ok() { start_level(chosen, settled) } else { None };
        if let Ok(mut level) = self.shared.start_level.lock() {
            *level = start;
        }
        guard.release();
        keep_level(self.program(), Arc::clone(&self.shared.wake));
        if config.restore_focus {
            // Put back what the link changed: a player window that was out of sight goes down
            // again, if the watch during the link (`WindowKeeper`) left one up, and the window
            // that had the focus gets it back.
            put_back(&stood);
            let restored = Self::restore_focus(before).await;
            if let Ok(loaded) = &mut result {
                loaded.focus_restored = restored;
            }
        }
        result
    }

    async fn play(&self) -> Result<(), CommandError> {
        let session = self.session()?;
        // The first play after a load starts muted and stays so until the player plays at the
        // level it should: TIDAL raises its mixer level as a track starts, and that was heard
        // as a loud first moment (the owner, 2026-12-13).
        let start = self.shared.start_level.lock().ok().and_then(|mut level| level.take());
        let guard = start.map(|_| {
            let mut guard = MuteGuard::new(self.program(), self.shared.config.mute_notes.clone());
            guard.engage();
            guard
        });
        let sent = if self.by_page(attach::Control::Play).await.is_some() {
            Ok(())
        } else {
            self.command(&session, Control::Play).await
        };
        match (start, guard) {
            // The hold goes on by itself, so that play returns when the player was asked, as
            // before: the engine times the start from the player's own reports.
            (Some(level), Some(guard)) if sent.is_ok() => {
                tokio::spawn(start_at(self.levels(), self.rx.clone(), level, guard));
            }
            (_, Some(mut guard)) => guard.release(),
            _ => {}
        }
        sent
    }

    async fn pause(&self) -> Result<(), CommandError> {
        let session = self.session()?;
        if self.by_page(attach::Control::Pause).await.is_some() {
            return Ok(());
        }
        self.command(&session, Control::Pause).await
    }

    async fn seek(&self, position_ms: u32) -> Result<(), CommandError> {
        let session = self.session()?;
        self.seek_confirmed(&session, position_ms).await.map(|_| ())
    }

    /// The player's own volume where its page answers, and else the level of its session in
    /// the Windows mixer.
    async fn volume(&self) -> Option<f32> {
        if let Some(Some(level)) = self.by_page(attach::Control::Level).await {
            return Some(level);
        }
        raw::audio_sessions(self.program()).ok()?.first().map(|s| s.volume)
    }

    async fn set_volume(&self, level: f32) -> Result<(), CommandError> {
        if !(0.0..=1.0).contains(&level) {
            return Err(CommandError::Invalid(format!("volume {level} is outside 0 to 1")));
        }
        self.volume.wanted.store(level.to_bits(), Ordering::Relaxed);
        let mut sent = self.volume.sent.lock().await;
        let session = self.shared.wake.session_generation.load(Ordering::Relaxed);
        let Some(level) =
            to_send(session, f32::from_bits(self.volume.wanted.load(Ordering::Relaxed)), *sent)
        else {
            return Ok(());
        };
        if self.by_page(attach::Control::Volume(level)).await.is_some() {
            // The player's own slider moved. The level in the mixer is left as it is: raising
            // it could make the player louder at once.
            *sent = Some((session, level));
            if let Ok(mut chosen) = self.shared.wake.volume.lock() {
                *chosen = None;
            }
            return Ok(());
        }
        *sent = None;
        match raw::set_volume(self.program(), level) {
            Ok(0) => Err(CommandError::Unsupported(
                "the player has no audio session on the default playback device".into(),
            )),
            Ok(_) => {
                if let Ok(mut chosen) = self.shared.wake.volume.lock() {
                    *chosen = Some(level);
                }
                Ok(())
            }
            Err(error) => Err(failed(error)),
        }
    }

    fn muted(&self) -> bool {
        raw::mute_held(self.program())
    }

    async fn set_muted(&self, muted: bool) -> Result<(), CommandError> {
        let program = self.program();
        if program.is_empty() {
            return Err(CommandError::Unsupported("this player has no program to mute".into()));
        }
        let turn = self.mute_turn.fetch_add(1, Ordering::Relaxed) + 1;
        let notes = self.shared.config.mute_notes.clone();
        raw::hold_mute(program, muted);
        // With no session yet the mute is still held: the watch below mutes the first one.
        if let Err(error) = raw::set_mute(program, muted) {
            raw::hold_mute(program, false);
            if let Some(folder) = &notes {
                held::clear_own(folder, program);
            }
            return Err(failed(error));
        }
        if let Some(folder) = &notes {
            if muted { held::write_own(folder, program) } else { held::clear_own(folder, program) }
        }
        if muted {
            keep_muted(program, Arc::clone(&self.mute_turn), turn);
        }
        Ok(())
    }
}

/// How often a held mute looks at the mixer for a session that is not muted.
const MUTE_LOOK: Duration = Duration::from_millis(250);

/// Keeps the listener's mute on every session of the player for as long as it is held. TIDAL
/// opens its playing session only once it plays, and a player can open a new one with a new
/// track; the mute covers those too. Ends when the mute is taken off or a newer one watches.
pub(super) fn keep_muted(program: &'static str, turns: Arc<AtomicU64>, turn: u64) {
    tokio::spawn(async move {
        while raw::mute_held(program) && turns.load(Ordering::Relaxed) == turn {
            let open =
                raw::audio_sessions(program).is_ok_and(|all| all.iter().any(|one| !one.muted));
            if open {
                let _ = raw::set_mute(program, true);
            }
            sleep(MUTE_LOOK).await;
        }
    });
}

/// How a window of the player stood before a load, if it was out of sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stood {
    /// On the taskbar.
    Minimized,
    /// Hidden: the player was closed to the notification area.
    Hidden,
}

/// What a load has to put back around the player: its windows that were out of sight, and the
/// window that had the focus.
#[derive(Clone, Copy)]
struct Windows<'a> {
    stood: &'a [(isize, Stood)],
    foreground: isize,
}

/// The windows of the player that are out of sight now, with how each stands.
fn out_of_sight(program: &str) -> Vec<(isize, Stood)> {
    raw::player_windows(program)
        .into_iter()
        .filter_map(|window| {
            if !window.shown {
                Some((window.hwnd, Stood::Hidden))
            } else if window.minimized {
                Some((window.hwnd, Stood::Minimized))
            } else {
                None
            }
        })
        .collect()
}

/// Takes down every one of these windows that has come up since. A window that was minimized
/// is minimized again. One that was hidden goes to the taskbar and not back into hiding: the
/// player thinks it is on show now, and a window hidden behind its back could be one its own
/// icon no longer brings up. Returns whether a window had come up.
fn put_back(stood: &[(isize, Stood)]) -> bool {
    let mut any = false;
    for &(window, how) in stood {
        if !raw::is_up(window) {
            continue;
        }
        match how {
            Stood::Minimized => raw::minimize_window(window),
            Stood::Hidden => raw::minimize_quietly(window),
        }
        any = true;
    }
    any
}

/// How often the player's windows are looked at while a link is being opened.
const KEEP_EVERY: Duration = Duration::from_millis(30);

/// Watches the player's windows for as long as it lives, and puts each back the moment it comes
/// up, with the focus. Without it a window the link brought up stayed up until the whole load
/// was over, which is seconds (a listener, 2026-12-15: "i have spotify minimized but when the
/// song changes it brings spotify up").
struct WindowKeeper(JoinHandle<()>);

impl WindowKeeper {
    fn start(stood: Vec<(isize, Stood)>, foreground: isize) -> Self {
        Self(tokio::spawn(async move {
            if stood.is_empty() {
                return;
            }
            loop {
                let came_up = put_back(&stood);
                // The player can also take the focus without coming up: a minimized Spotify
                // held it for about a tenth of a second (docs/evidence/e2e/player-window.md).
                let now = raw::foreground_window();
                let taken = came_up || stood.iter().any(|&(window, _)| window == now);
                if taken && foreground != 0 && now != foreground {
                    raw::focus_window(foreground);
                }
                sleep(KEEP_EVERY).await;
            }
        }))
    }
}

impl Drop for WindowKeeper {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;

    fn own_program() -> String {
        let path = std::env::current_exe().expect("the test's own program");
        path.file_name().expect("a file name").to_string_lossy().into_owned()
    }

    fn stood(window: isize) -> Vec<(isize, Stood)> {
        out_of_sight(&own_program()).into_iter().filter(|(w, _)| *w == window).collect()
    }

    #[test]
    fn a_window_that_was_hidden_goes_to_the_taskbar_when_it_comes_up() {
        let window = raw::test_window();
        let before = stood(window);
        assert_eq!(before, vec![(window, Stood::Hidden)]);
        // Still hidden: nothing to put back.
        assert!(!put_back(&before));
        raw::show_quietly(window);
        assert!(raw::is_up(window));
        assert!(put_back(&before));
        assert!(raw::is_minimized(window, true));
    }

    #[test]
    fn a_window_that_was_minimized_is_minimized_again_and_one_on_show_is_left_alone() {
        let window = raw::test_window();
        raw::show_quietly(window);
        // On show before the load: not Orca's to take down.
        assert!(stood(window).is_empty());
        raw::minimize_quietly(window);
        let before = stood(window);
        assert_eq!(before, vec![(window, Stood::Minimized)]);
        raw::show_quietly(window);
        assert!(raw::is_up(window));
        assert!(put_back(&before));
        assert!(raw::is_minimized(window, true));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_volume_move_sends_the_newest_level_once() {
        assert_eq!(super::to_send(1, 0.4, None), Some(0.4));
        assert_eq!(super::to_send(1, 0.4, Some((1, 0.3))), Some(0.4));
        assert_eq!(super::to_send(1, 0.4, Some((1, 0.4))), None, "a move overtaken by a later one");
        assert_eq!(super::to_send(2, 0.4, Some((1, 0.4))), Some(0.4), "player restarted");
    }

    #[test]
    fn tidal_seek_to_start_uses_the_smallest_nonzero_target() {
        use super::{ProviderKind, seek_target};
        assert_eq!(seek_target(ProviderKind::Tidal, 0), 1);
        assert_eq!(seek_target(ProviderKind::Spotify, 0), 0);
        for ms in [1, 32_519, u32::MAX] {
            assert_eq!(seek_target(ProviderKind::Tidal, ms), ms);
        }
    }
    #[test]
    fn tidal_restart_waits_for_a_real_mixer_reading_before_release() {
        use super::{START_PLAYING, START_STEADY, Start, start_step};
        let mut steady = START_STEADY - 1;
        assert_eq!(start_step(0.12, Some(START_PLAYING), None, &mut steady), Start::Hold);
        assert_eq!(steady, 0);
        assert_eq!(
            start_step(0.12, Some(START_PLAYING), Some(0.7), &mut steady),
            Start::PutBack(0.12)
        );
    }

    #[test]
    fn a_first_play_holds_until_it_plays_at_its_level() {
        use std::time::Duration;

        use super::{START_PLAYING, START_STEADY, Start, start_step};
        let mut steady = 0;
        // Not playing yet: hold.
        assert_eq!(start_step(0.12, None, Some(0.12), &mut steady), Start::Hold);
        // Playing, and the player raised its level: put it back.
        let early = Some(Duration::from_millis(40));
        assert_eq!(start_step(0.12, early, Some(0.21), &mut steady), Start::PutBack(0.12));
        // Right level, but too soon after play: hold, counting.
        assert_eq!(start_step(0.12, early, Some(0.12), &mut steady), Start::Hold);
        let late = Some(START_PLAYING);
        for _ in 1..START_STEADY - 1 {
            assert_eq!(start_step(0.12, late, Some(0.12), &mut steady), Start::Hold);
        }
        assert_eq!(start_step(0.12, late, Some(0.121), &mut steady), Start::Release);
        // A rise after a run of right looks starts the count again.
        let mut steady = START_STEADY;
        assert_eq!(start_step(0.12, late, Some(0.3), &mut steady), Start::PutBack(0.12));
        assert_eq!(steady, 0);
    }

    /// A TIDAL whose mixer level and slider the test sets. `writes` is what TIDAL writes into
    /// its mixer, each at its time after the start, as in the recording of 2026-12-22.
    #[derive(Clone)]
    struct FakeTidal(std::sync::Arc<FakeState>);

    struct FakeState {
        since: tokio::time::Instant,
        own: Option<f32>,
        mixer: std::sync::Mutex<f32>,
        writes: std::sync::Mutex<Vec<(u64, f32)>>,
    }

    impl FakeTidal {
        fn new(mixer: f32, own: Option<f32>, writes: &[(u64, f32)]) -> Self {
            Self(std::sync::Arc::new(FakeState {
                since: tokio::time::Instant::now(),
                own,
                mixer: std::sync::Mutex::new(mixer),
                writes: std::sync::Mutex::new(writes.to_vec()),
            }))
        }

        fn mixer(&self) -> f32 {
            let now = self.0.since.elapsed().as_millis() as u64;
            let mut mixer = self.0.mixer.lock().expect("the mixer");
            self.0.writes.lock().expect("the writes").retain(|&(at, level)| {
                if at <= now {
                    *mixer = level;
                }
                at > now
            });
            *mixer
        }
    }

    impl super::Levels for FakeTidal {
        fn loudest(&self) -> Option<f32> {
            Some(self.mixer())
        }

        fn put(&self, level: f32) {
            *self.0.mixer.lock().expect("the mixer") = level;
        }

        async fn own(&self) -> Option<f32> {
            self.0.own
        }
    }

    fn playing() -> super::watch::Receiver<super::Observation> {
        super::watch::channel(super::Observation::new(super::PlayerState::Playing)).1
    }

    /// Runs the watch after a load that found `mixer`, and returns the level it leaves.
    async fn after_load(mixer: f32, own: Option<f32>, writes: &[(u64, f32)]) -> f32 {
        let tidal = FakeTidal::new(mixer, own, writes);
        super::keep_settled(tidal.clone(), mixer, playing()).await;
        tidal.mixer()
    }

    /// Runs a held first play, and returns the level at which the mute comes off.
    async fn after_start(
        chosen: Option<f32>,
        mixer: f32,
        own: Option<f32>,
        writes: &[(u64, f32)],
    ) -> f32 {
        let tidal = FakeTidal::new(mixer, own, writes);
        let start = super::start_level(chosen, Some(mixer)).expect("a level");
        // No program has this name, so the guard finds no session to mute.
        let guard = super::MuteGuard::new("orca-test-no-such-player.exe", None);
        super::start_at(tidal.clone(), playing(), start, guard).await;
        tidal.mixer()
    }

    #[tokio::test(start_paused = true)]
    async fn tidal_at_no_mixer_level_yet_keeps_the_level_of_its_slider() {
        // TIDAL writes its slider's level: it stays.
        assert_eq!(after_load(0.0, Some(0.09), &[(2000, 0.09)]).await, 0.09);
        assert_eq!(after_start(None, 0.0, Some(0.09), &[(60, 0.09)]).await, 0.09);
    }

    #[tokio::test(start_paused = true)]
    async fn tidal_jumping_to_full_goes_back_to_the_level_of_its_slider() {
        assert_eq!(after_load(0.0, Some(0.09), &[(40, 1.0)]).await, 0.09);
        assert_eq!(after_start(None, 0.0, Some(0.09), &[(60, 1.0)]).await, 0.09);
        // A level the load did settle on is the one kept, also below the slider's.
        assert_eq!(after_load(0.05, Some(0.09), &[(40, 1.0)]).await, 0.05);
        assert_eq!(after_start(None, 0.05, Some(0.09), &[(60, 1.0)]).await, 0.05);
    }

    #[tokio::test(start_paused = true)]
    async fn tidal_with_its_slider_at_nothing_stays_silent() {
        assert_eq!(after_load(0.0, Some(0.0), &[(40, 1.0)]).await, 0.0);
        assert_eq!(after_start(None, 0.0, Some(0.0), &[(60, 1.0)]).await, 0.0);
        // The slider's level is not known: 0 stays, as before.
        assert_eq!(after_load(0.0, None, &[(40, 1.0)]).await, 0.0);
        assert_eq!(after_start(None, 0.0, None, &[(60, 1.0)]).await, 0.0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_level_chosen_in_orca_wins_over_the_slider() {
        assert_eq!(after_start(Some(0.0), 0.0, Some(0.09), &[(60, 0.09)]).await, 0.0);
        assert_eq!(after_start(Some(0.3), 0.0, Some(0.09), &[(60, 1.0)]).await, 0.3);
    }

    #[tokio::test(start_paused = true)]
    async fn a_first_play_at_no_level_is_not_held_longer() {
        for own in [Some(0.09), Some(0.0)] {
            let since = tokio::time::Instant::now();
            after_start(None, 0.0, own, &[]).await;
            let at_zero = since.elapsed();
            let since = tokio::time::Instant::now();
            after_start(None, 0.09, own, &[]).await;
            assert_eq!(at_zero, since.elapsed());
        }
    }

    /// A player that takes a seek and publishes it, each at its time after the press.
    struct FakeSeeks {
        config: super::WinConfig,
        tx: std::sync::Arc<super::watch::Sender<super::Observation>>,
        /// The page answers after this long. `None`: there is no page.
        page_ms: Option<u64>,
        /// The player publishes the new position this long after the press. `None`: never.
        published_ms: Option<u64>,
        /// The media controls refuse this many times.
        refusals: std::sync::Mutex<u32>,
        sent: std::sync::Mutex<Vec<(u32, u128)>>,
        since: super::Instant,
    }

    impl FakeSeeks {
        fn new(state: super::PlayerState, position: Option<u32>) -> Self {
            let at = super::Instant::now();
            let mut seen = super::Observation::new(state);
            seen.position = position.map(|ms| crate::types::Position { ms, at });
            Self {
                config: super::WinConfig::default(),
                tx: std::sync::Arc::new(super::watch::channel(seen).0),
                page_ms: Some(5),
                published_ms: Some(10),
                refusals: std::sync::Mutex::new(0),
                sent: std::sync::Mutex::new(Vec::new()),
                since: at,
            }
        }

        fn take(&self, ms: u32) {
            self.sent.lock().expect("sent").push((ms, self.since.elapsed().as_millis()));
            let Some(after) = self.published_ms else { return };
            let tx = std::sync::Arc::clone(&self.tx);
            tokio::spawn(async move {
                super::sleep(super::Duration::from_millis(after)).await;
                let at = super::Instant::now();
                tx.send_modify(|seen| seen.position = Some(crate::types::Position { ms, at }));
            });
        }

        async fn seek(&self, target_ms: u32) -> Result<u32, super::CommandError> {
            super::sleep(super::Duration::from_millis(100)).await;
            super::seek_confirmed(self, self.tx.subscribe(), target_ms).await
        }

        fn sent(&self) -> Vec<u32> {
            self.sent.lock().expect("sent").iter().map(|(ms, _)| *ms).collect()
        }
    }

    impl super::Seeks for FakeSeeks {
        fn provider(&self) -> super::ProviderKind {
            super::ProviderKind::Spotify
        }

        fn config(&self) -> &super::WinConfig {
            &self.config
        }

        async fn by_page(&self, wire_ms: u32) -> super::Pressed {
            let Some(after) = self.page_ms else { return super::Pressed::No };
            self.take(wire_ms);
            super::sleep(super::Duration::from_millis(after.min(3_000))).await;
            if after > 3_000 { super::Pressed::Unknown } else { super::Pressed::Yes }
        }

        async fn by_controls(&self, wire_ms: u32) -> Result<bool, super::CommandError> {
            {
                let mut refusals = self.refusals.lock().expect("refusals");
                if *refusals > 0 {
                    *refusals -= 1;
                    return Ok(false);
                }
            }
            self.take(wire_ms);
            Ok(true)
        }

        fn same_session(&self) -> bool {
            true
        }
    }

    use super::{CommandError, PlayerState::Paused, PlayerState::Playing};

    #[tokio::test(start_paused = true)]
    async fn a_page_that_answers_late_does_not_make_the_seek_play_twice() {
        // The last one is a page that did the seek and did not answer in time.
        for page_ms in [5, 60, 400, 2_500, 9_000] {
            let mut player = FakeSeeks::new(Playing, Some(30_000));
            player.page_ms = Some(page_ms);
            let landed = player.seek(60_000).await;
            assert_eq!(landed, Ok(60_000), "the page took {page_ms} ms");
            assert_eq!(player.sent(), [60_000], "the page took {page_ms} ms");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_running_player_is_never_sent_a_seek_it_took_again() {
        let mut player = FakeSeeks::new(Playing, Some(30_000));
        player.published_ms = None;
        assert_eq!(player.seek(60_000).await, Err(CommandError::Timeout));
        assert_eq!(player.sent(), [60_000]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_running_player_that_shows_loading_for_a_moment_is_not_sent_back() {
        let mut player = FakeSeeks::new(Playing, Some(30_000));
        player.published_ms = None;
        let tx = std::sync::Arc::clone(&player.tx);
        tokio::spawn(async move {
            super::sleep(super::Duration::from_millis(150)).await;
            tx.send_replace(super::Observation::new(super::PlayerState::Loading));
        });
        assert_eq!(player.seek(60_000).await, Err(CommandError::Timeout));
        assert_eq!(player.sent(), [60_000]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_seek_is_sent_for_where_the_player_should_be_by_then() {
        let mut player = FakeSeeks::new(Playing, Some(30_000));
        player.page_ms = None;
        player.refusals = std::sync::Mutex::new(3);
        assert_eq!(player.seek(60_000).await, Ok(60_300));
        assert_eq!(player.sent(), [60_300]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_load_whose_track_already_stands_at_its_start_is_over_at_once() {
        // Spotify had the position 0 already and published nothing for a seek to 0. Every try
        // ran out, and the load failed after 2.5 s.
        let mut player = FakeSeeks::new(Paused, Some(0));
        player.published_ms = None;
        let began = super::Instant::now();
        assert_eq!(player.seek(0).await, Ok(0));
        assert!(began.elapsed().as_millis() < 200, "{:?}", began.elapsed());
        assert_eq!(player.sent(), [0]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_paused_player_that_publishes_nothing_is_taken_at_its_pages_word() {
        // The media controls still show where the track before stood.
        let mut player = FakeSeeks::new(Paused, Some(215_000));
        player.published_ms = None;
        assert_eq!(player.seek(0).await, Ok(0));
        assert_eq!(player.sent(), [0, 0]);
        // Without the page there is nobody to believe.
        player.page_ms = None;
        assert_eq!(player.seek(0).await, Err(CommandError::Timeout));
    }

    #[test]
    fn a_report_from_before_a_seek_says_nothing_about_it() {
        let pressed = super::Instant::now() + super::Duration::from_secs(5);
        let seen = |ms, before| {
            let at = pressed - super::Duration::from_millis(before);
            let mut seen = super::Observation::new(Playing);
            seen.position = Some(crate::types::Position { ms, at });
            seen
        };
        assert_eq!(super::lands(&seen(60_000, 100), 60_000, pressed), None);
        assert_eq!(super::lands(&seen(60_000, 10), 60_000, pressed), Some(60_000));
        assert_eq!(super::lands(&seen(61_000, 0), 60_000, pressed), None);
    }
}
