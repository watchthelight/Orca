// <wtl> project: orca | file: crates/players/src/sim.rs | author: watchthelight </wtl>
//! A deterministic player on tokio's clock. It runs under `tokio::time::pause()`.
//!
//! It behaves like the real players in the ways the engine has to cope with: commands take time,
//! a load takes time, sound starts a little after `play`, the position is published every so
//! often with noise and between publications has to be carried forward, and the player's own
//! clock can run a little fast or slow. Failures can be switched on. The `user_*` methods stand
//! for the listener using the player directly.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use async_trait::async_trait;
use orca_protocol::{Capability, PlayerState, ProviderKind};
use tokio::sync::watch;
use tokio::time::{Instant, sleep};

use crate::matching::valid_track_id;
use crate::types::{
    CommandError, LoadError, LoadRequest, Loaded, Observation, ObservedTrack, Player, Position,
};

/// How the simulated player behaves.
#[derive(Debug, Clone, PartialEq)]
pub struct SimConfig {
    /// Time from a command to its effect.
    pub command_latency: Duration,
    /// Time a load takes.
    pub load_time: Duration,
    /// How often the position is published while playing. Zero: only on state changes.
    pub publish_interval: Duration,
    /// A published position is off by up to this many milliseconds either way.
    pub position_noise_ms: u32,
    /// Time between `play` and sound. The state says playing at once.
    pub start_latency: Duration,
    /// The player's clock runs fast (positive) or slow (negative), in parts per million.
    pub rate_error_ppm: i32,
    /// Seed of the noise. The same seed gives the same noise.
    pub seed: u64,
    /// Volume at the start.
    pub volume: f32,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            command_latency: Duration::from_millis(15),
            load_time: Duration::from_millis(300),
            publish_interval: Duration::from_millis(500),
            position_noise_ms: 0,
            start_latency: Duration::from_millis(80),
            rate_error_ppm: 0,
            seed: 1,
            volume: 1.0,
        }
    }
}

struct State {
    config: SimConfig,
    player: PlayerState,
    track: Option<ObservedTrack>,
    /// Position in milliseconds at `anchor_at`.
    anchor_ms: f64,
    anchor_at: Instant,
    /// Sound begins here while playing. Later than `anchor_at` right after `play`.
    audio_from: Instant,
    changed: u64,
    rng: u64,
    volume: f32,
    /// The listener's mute on this computer. Playback goes on under it.
    muted: bool,
    advert: bool,
    load_failure: Option<LoadError>,
    reject: bool,
    absent: bool,
    skips: u32,
}

impl State {
    /// Where the audio is at `now`, by the player's own clock.
    fn audible(&self, now: Instant) -> f64 {
        let mut ms = self.anchor_ms;
        if self.player == PlayerState::Playing {
            let sounding = now.saturating_duration_since(self.audio_from).as_secs_f64() * 1000.0;
            ms += sounding * (1.0 + f64::from(self.config.rate_error_ppm) / 1_000_000.0);
        }
        match &self.track {
            Some(track) if track.duration_ms > 0 => ms.min(f64::from(track.duration_ms)),
            _ => ms,
        }
    }

    fn noise(&mut self) -> f64 {
        let bound = i64::from(self.config.position_noise_ms);
        if bound == 0 {
            return 0.0;
        }
        // xorshift64: small, and the same on every machine.
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x % (2 * bound as u64 + 1)) as i64 - bound) as f64
    }

    fn observation(&mut self, now: Instant) -> Observation {
        self.changed += 1;
        let position = if self.track.is_some() && !self.absent {
            let ms = (self.audible(now) + self.noise()).round().max(0.0);
            Some(Position { ms: ms as u32, at: now })
        } else {
            None
        };
        Observation {
            state: self.player,
            track: self.track.clone(),
            position,
            changed: self.changed,
        }
    }
}

struct Shared {
    state: Mutex<State>,
    tx: watch::Sender<Observation>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Publishes the player as it is now. Call with the lock held.
    fn publish(&self, state: &mut State) {
        let observation = state.observation(Instant::now());
        self.tx.send_replace(observation);
    }
}

/// A deterministic player for tests. Cloning gives another handle to the same player. It must be
/// created inside a tokio runtime, which it uses to publish the position.
#[derive(Clone)]
pub struct SimPlayer {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for SimPlayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.shared.lock();
        f.debug_struct("SimPlayer")
            .field("state", &state.player)
            .field("track", &state.track.as_ref().map(|t| &t.title))
            .finish_non_exhaustive()
    }
}

impl Default for SimPlayer {
    fn default() -> Self {
        Self::new(SimConfig::default())
    }
}

impl SimPlayer {
    pub fn new(config: SimConfig) -> Self {
        let now = Instant::now();
        let state = State {
            player: PlayerState::Idle,
            track: None,
            anchor_ms: 0.0,
            anchor_at: now,
            audio_from: now,
            changed: 0,
            rng: config.seed.max(1),
            volume: config.volume,
            muted: false,
            advert: false,
            load_failure: None,
            reject: false,
            absent: false,
            skips: 0,
            config,
        };
        let (tx, _rx) = watch::channel(Observation::new(PlayerState::Idle));
        let shared = Arc::new(Shared { state: Mutex::new(state), tx });
        tokio::spawn(tick(Arc::downgrade(&shared)));
        Self { shared }
    }

    pub fn config(&self) -> SimConfig {
        self.shared.lock().config.clone()
    }

    /// Changes the knobs. Takes effect from the next command or publication.
    pub fn update_config(&self, change: impl FnOnce(&mut SimConfig)) {
        change(&mut self.shared.lock().config);
    }

    /// The player disappears (closed) or comes back (idle, nothing loaded).
    pub fn set_absent(&self, absent: bool) {
        let mut state = self.shared.lock();
        state.absent = absent;
        state.track = None;
        state.anchor_ms = 0.0;
        state.player = if absent { PlayerState::Absent } else { PlayerState::Idle };
        self.shared.publish(&mut state);
    }

    /// An advertisement of the player's begins or ends.
    pub fn set_advert(&self, advert: bool) {
        let mut state = self.shared.lock();
        state.advert = advert;
        self.shared.publish(&mut state);
    }

    /// Makes every load fail with this error, after the load time. `None` ends it.
    pub fn set_load_failure(&self, failure: Option<LoadError>) {
        self.shared.lock().load_failure = failure;
    }

    /// Makes the player refuse every command and load.
    pub fn set_commands_rejected(&self, rejected: bool) {
        self.shared.lock().reject = rejected;
    }

    /// Where the audio really is now, by the player's own clock. The truth a published position
    /// is measured against.
    pub fn audible_position_ms(&self) -> Option<f64> {
        let state = self.shared.lock();
        state.track.as_ref().map(|_| state.audible(Instant::now()))
    }

    /// Whether sound is coming out now: playing, and past the start latency.
    pub fn is_sounding(&self) -> bool {
        let state = self.shared.lock();
        state.player == PlayerState::Playing && Instant::now() >= state.audio_from
    }

    /// The listener pauses in the player.
    pub fn user_pause(&self) {
        let mut state = self.shared.lock();
        apply_pause(&mut state, Instant::now());
        self.shared.publish(&mut state);
    }

    /// The listener presses play in the player.
    pub fn user_play(&self) {
        let mut state = self.shared.lock();
        apply_play(&mut state, Instant::now());
        self.shared.publish(&mut state);
    }

    /// The listener drags the position bar.
    pub fn user_seek(&self, ms: u32) {
        let mut state = self.shared.lock();
        apply_seek(&mut state, ms, Instant::now());
        self.shared.publish(&mut state);
    }

    /// The listener skips to a track of the player's own. It starts playing.
    pub fn user_next(&self) {
        let mut state = self.shared.lock();
        if state.absent {
            return;
        }
        let now = Instant::now();
        state.skips += 1;
        state.track = Some(ObservedTrack {
            title: format!("Other track {}", state.skips),
            artists: vec!["Sim Artist".into()],
            album: None,
            duration_ms: 180_000,
        });
        state.anchor_ms = 0.0;
        state.anchor_at = now;
        state.audio_from = now + state.config.start_latency;
        state.player = PlayerState::Playing;
        self.shared.publish(&mut state);
    }

    /// Time a command takes, after the checks that make it fail at once.
    async fn gate(&self) -> Result<(), CommandError> {
        let latency = {
            let state = self.shared.lock();
            if state.absent {
                return Err(CommandError::NoPlayer);
            }
            if state.reject {
                return Err(CommandError::Rejected("commands are switched off".into()));
            }
            state.config.command_latency
        };
        if !latency.is_zero() {
            sleep(latency).await;
        }
        if self.shared.lock().absent {
            return Err(CommandError::NoPlayer);
        }
        Ok(())
    }
}

fn apply_pause(state: &mut State, now: Instant) {
    if state.player == PlayerState::Playing {
        state.anchor_ms = state.audible(now);
        state.anchor_at = now;
        state.player = PlayerState::Paused;
    }
}

fn apply_play(state: &mut State, now: Instant) {
    if state.track.is_some() && state.player == PlayerState::Paused {
        state.anchor_at = now;
        state.audio_from = now + state.config.start_latency;
        state.player = PlayerState::Playing;
    }
}

fn apply_seek(state: &mut State, ms: u32, now: Instant) {
    let Some(track) = &state.track else { return };
    let ms = if track.duration_ms > 0 { ms.min(track.duration_ms) } else { ms };
    state.anchor_ms = f64::from(ms);
    state.anchor_at = now;
    // A seek while playing keeps the sound going.
    state.audio_from = now;
}

/// Publishes the position while the player plays, and stops at the end of the track.
async fn tick(shared: Weak<Shared>) {
    loop {
        let Some(strong) = shared.upgrade() else { return };
        let interval = strong.lock().config.publish_interval;
        drop(strong);
        sleep(if interval.is_zero() { Duration::from_secs(1) } else { interval }).await;
        let Some(shared) = shared.upgrade() else { return };
        let mut state = shared.lock();
        if state.player != PlayerState::Playing {
            continue;
        }
        let now = Instant::now();
        let ended = state
            .track
            .as_ref()
            .is_some_and(|t| t.duration_ms > 0 && state.audible(now) >= f64::from(t.duration_ms));
        if ended {
            let end = state.track.as_ref().map_or(0, |t| t.duration_ms);
            state.anchor_ms = f64::from(end);
            state.anchor_at = now;
            state.player = PlayerState::Paused;
            shared.publish(&mut state);
        } else if !state.config.publish_interval.is_zero() {
            shared.publish(&mut state);
        }
    }
}

#[async_trait]
impl Player for SimPlayer {
    fn provider(&self) -> ProviderKind {
        ProviderKind::Simulated
    }

    fn capabilities(&self) -> Vec<Capability> {
        if self.shared.lock().absent {
            return Vec::new();
        }
        vec![
            Capability::ObserveTrack,
            Capability::Position,
            Capability::Play,
            Capability::Pause,
            Capability::Seek,
            Capability::LoadTrack,
        ]
    }

    fn observe(&self) -> Observation {
        self.shared.tx.borrow().clone()
    }

    fn watch(&self) -> watch::Receiver<Observation> {
        self.shared.tx.subscribe()
    }

    async fn load(&self, request: &LoadRequest) -> Result<Loaded, LoadError> {
        let started = Instant::now();
        if !valid_track_id(ProviderKind::Simulated, &request.id) {
            return Err(LoadError::Unavailable(format!("not a track id: {:?}", request.id)));
        }
        let load_time = {
            let mut state = self.shared.lock();
            if state.absent {
                return Err(LoadError::Player("the player is not running".into()));
            }
            if state.reject {
                return Err(LoadError::Player("commands are switched off".into()));
            }
            state.track = None;
            state.anchor_ms = 0.0;
            state.player = PlayerState::Loading;
            self.shared.publish(&mut state);
            state.config.load_time
        };
        sleep(load_time).await;

        let mut state = self.shared.lock();
        if state.absent {
            return Err(LoadError::Player("the player went away".into()));
        }
        if let Some(failure) = state.load_failure.clone() {
            state.player = PlayerState::Idle;
            self.shared.publish(&mut state);
            return Err(failure);
        }
        let track = ObservedTrack {
            title: request.expect.title.clone(),
            artists: request.expect.artists.clone(),
            album: None,
            duration_ms: request.expect.duration_ms,
        };
        let now = Instant::now();
        let position_ms = if track.duration_ms > 0 {
            request.start_ms.min(track.duration_ms)
        } else {
            request.start_ms
        };
        state.track = Some(track.clone());
        state.anchor_ms = f64::from(position_ms);
        state.anchor_at = now;
        state.audio_from = now;
        state.player = PlayerState::Paused;
        self.shared.publish(&mut state);
        Ok(Loaded {
            took: started.elapsed(),
            track,
            preview: false,
            position_ms,
            focus_restored: None,
        })
    }

    async fn play(&self) -> Result<(), CommandError> {
        self.gate().await?;
        let mut state = self.shared.lock();
        if state.track.is_none() {
            return Err(CommandError::Rejected("nothing is loaded".into()));
        }
        apply_play(&mut state, Instant::now());
        self.shared.publish(&mut state);
        Ok(())
    }

    async fn pause(&self) -> Result<(), CommandError> {
        self.gate().await?;
        let mut state = self.shared.lock();
        apply_pause(&mut state, Instant::now());
        self.shared.publish(&mut state);
        Ok(())
    }

    async fn seek(&self, position_ms: u32) -> Result<(), CommandError> {
        self.gate().await?;
        let mut state = self.shared.lock();
        if state.track.is_none() {
            return Err(CommandError::Rejected("nothing is loaded".into()));
        }
        apply_seek(&mut state, position_ms, Instant::now());
        self.shared.publish(&mut state);
        Ok(())
    }

    async fn volume(&self) -> Option<f32> {
        let state = self.shared.lock();
        (!state.absent).then_some(state.volume)
    }

    async fn set_volume(&self, level: f32) -> Result<(), CommandError> {
        if !(0.0..=1.0).contains(&level) {
            return Err(CommandError::Invalid(format!("volume {level} is outside 0 to 1")));
        }
        self.gate().await?;
        self.shared.lock().volume = level;
        Ok(())
    }

    fn muted(&self) -> bool {
        self.shared.lock().muted
    }

    fn advert(&self) -> bool {
        self.shared.lock().advert
    }

    async fn set_muted(&self, muted: bool) -> Result<(), CommandError> {
        // The mute is the mixer's, not the player's: it holds with no player open, as it does on
        // Windows, and it touches neither the playback nor the volume.
        self.shared.lock().muted = muted;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Expect;

    fn request(start_ms: u32) -> LoadRequest {
        LoadRequest {
            id: "track-1".into(),
            steps: 0,
            start_ms,
            expect: Expect {
                title: "Subwoofer Lullaby".into(),
                artists: vec!["C418".into()],
                duration_ms: 208_562,
            },
        }
    }

    fn quiet() -> SimConfig {
        SimConfig { publish_interval: Duration::ZERO, ..SimConfig::default() }
    }

    async fn loaded(config: SimConfig) -> SimPlayer {
        let player = SimPlayer::new(config);
        player.load(&request(10_000)).await.expect("load");
        player
    }

    #[tokio::test(start_paused = true)]
    async fn reports_a_simulated_provider_with_its_capabilities() {
        let player = SimPlayer::default();
        assert_eq!(player.provider(), ProviderKind::Simulated);
        assert!(player.capabilities().contains(&Capability::LoadTrack));
        player.set_absent(true);
        assert!(player.capabilities().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_load_takes_the_load_time_and_holds_the_track_paused() {
        let player = SimPlayer::new(SimConfig { load_time: Duration::from_millis(700), ..quiet() });
        let mut rx = player.watch();
        let started = Instant::now();
        let loaded = player.load(&request(10_000)).await.expect("load");
        assert_eq!(started.elapsed(), Duration::from_millis(700));
        assert_eq!(loaded.took, Duration::from_millis(700));
        assert_eq!(loaded.position_ms, 10_000);
        let seen = player.observe();
        assert_eq!(seen.state, PlayerState::Paused);
        assert_eq!(seen.track.as_ref().map(|t| t.title.as_str()), Some("Subwoofer Lullaby"));
        assert_eq!(seen.position.map(|p| p.ms), Some(10_000));
        // The watcher saw Loading on the way.
        assert!(rx.has_changed().expect("sender alive"));
        rx.borrow_and_update();
    }

    #[tokio::test(start_paused = true)]
    async fn loading_shows_loading_with_no_track() {
        let player = SimPlayer::new(quiet());
        let other = player.clone();
        let task = tokio::spawn(async move { other.load(&request(0)).await });
        tokio::task::yield_now().await;
        sleep(Duration::from_millis(100)).await;
        let seen = player.observe();
        assert_eq!(seen.state, PlayerState::Loading);
        assert!(seen.track.is_none());
        task.await.expect("join").expect("load");
    }

    #[tokio::test(start_paused = true)]
    async fn commands_take_the_command_latency() {
        let player =
            loaded(SimConfig { command_latency: Duration::from_millis(250), ..quiet() }).await;
        let started = Instant::now();
        player.play().await.expect("play");
        assert_eq!(started.elapsed(), Duration::from_millis(250));
        assert_eq!(player.observe().state, PlayerState::Playing);
        let started = Instant::now();
        player.pause().await.expect("pause");
        assert_eq!(started.elapsed(), Duration::from_millis(250));
        assert_eq!(player.observe().state, PlayerState::Paused);
    }

    #[tokio::test(start_paused = true)]
    async fn sound_starts_after_the_start_latency() {
        let player = loaded(SimConfig {
            command_latency: Duration::ZERO,
            start_latency: Duration::from_millis(230),
            ..quiet()
        })
        .await;
        player.play().await.expect("play");
        // The state says playing at once, the sound does not.
        assert_eq!(player.observe().state, PlayerState::Playing);
        assert!(!player.is_sounding());
        sleep(Duration::from_millis(100)).await;
        assert_eq!(player.audible_position_ms(), Some(10_000.0));
        sleep(Duration::from_millis(130)).await;
        assert!(player.is_sounding());
        sleep(Duration::from_millis(1_000)).await;
        assert_eq!(player.audible_position_ms(), Some(11_000.0));
    }

    #[tokio::test(start_paused = true)]
    async fn the_position_is_published_at_the_interval() {
        let player = loaded(SimConfig {
            command_latency: Duration::ZERO,
            start_latency: Duration::ZERO,
            publish_interval: Duration::from_millis(500),
            ..SimConfig::default()
        })
        .await;
        player.play().await.expect("play");
        let mut rx = player.watch();
        rx.borrow_and_update();
        let mut stamps = Vec::new();
        for _ in 0..4 {
            rx.changed().await.expect("changed");
            let seen = rx.borrow_and_update().clone();
            stamps.push(seen.position.expect("position"));
        }
        for pair in stamps.windows(2) {
            assert_eq!(pair[1].at - pair[0].at, Duration::from_millis(500));
            assert_eq!(pair[1].ms - pair[0].ms, 500);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_is_published_while_paused() {
        let player = loaded(SimConfig {
            publish_interval: Duration::from_millis(100),
            ..SimConfig::default()
        })
        .await;
        let before = player.observe().changed;
        sleep(Duration::from_secs(5)).await;
        assert_eq!(player.observe().changed, before);
    }

    #[tokio::test(start_paused = true)]
    async fn noise_stays_within_its_bound_and_repeats_with_the_seed() {
        let config = SimConfig {
            command_latency: Duration::ZERO,
            start_latency: Duration::ZERO,
            publish_interval: Duration::from_millis(100),
            position_noise_ms: 40,
            ..SimConfig::default()
        };
        let mut runs = Vec::new();
        for _ in 0..2 {
            let player = loaded(config.clone()).await;
            player.play().await.expect("play");
            let mut errors = Vec::new();
            let mut rx = player.watch();
            for _ in 0..30 {
                rx.changed().await.expect("changed");
                let seen = rx.borrow_and_update().clone();
                let position = seen.position.expect("position");
                let truth = player.audible_position_ms().expect("truth");
                errors.push(f64::from(position.ms) - truth);
            }
            assert!(errors.iter().all(|e| e.abs() <= 40.5), "{errors:?}");
            assert!(errors.iter().any(|e| e.abs() > 1.0), "noise should show");
            runs.push(errors);
        }
        assert_eq!(runs[0], runs[1]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_fast_clock_runs_ahead_by_its_ppm() {
        let player = loaded(SimConfig {
            command_latency: Duration::ZERO,
            start_latency: Duration::ZERO,
            rate_error_ppm: 5_000,
            ..quiet()
        })
        .await;
        player.play().await.expect("play");
        sleep(Duration::from_secs(100)).await;
        // 100 s at +5000 ppm is 500 ms ahead.
        let ms = player.audible_position_ms().expect("position");
        assert!((ms - 110_500.0).abs() < 0.5, "{ms}");

        let slow = loaded(SimConfig {
            command_latency: Duration::ZERO,
            start_latency: Duration::ZERO,
            rate_error_ppm: -2_000,
            ..quiet()
        })
        .await;
        slow.play().await.expect("play");
        sleep(Duration::from_secs(100)).await;
        let ms = slow.audible_position_ms().expect("position");
        assert!((ms - 109_800.0).abs() < 0.5, "{ms}");
    }

    #[tokio::test(start_paused = true)]
    async fn seek_moves_the_position_and_keeps_playing() {
        let player = loaded(SimConfig { command_latency: Duration::ZERO, ..quiet() }).await;
        player.play().await.expect("play");
        sleep(Duration::from_secs(1)).await;
        player.seek(50_000).await.expect("seek");
        assert_eq!(player.observe().state, PlayerState::Playing);
        sleep(Duration::from_secs(2)).await;
        assert_eq!(player.audible_position_ms(), Some(52_000.0));
        player.seek(10_000_000).await.expect("seek past the end clamps");
        assert_eq!(player.audible_position_ms(), Some(208_562.0));
    }

    #[tokio::test(start_paused = true)]
    async fn a_track_that_reaches_its_end_stops() {
        let player = SimPlayer::new(SimConfig {
            command_latency: Duration::ZERO,
            start_latency: Duration::ZERO,
            publish_interval: Duration::from_millis(250),
            ..SimConfig::default()
        });
        player.load(&request(207_000)).await.expect("load");
        player.play().await.expect("play");
        sleep(Duration::from_secs(3)).await;
        let seen = player.observe();
        assert_eq!(seen.state, PlayerState::Paused);
        assert_eq!(seen.position.map(|p| p.ms), Some(208_562));
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_load_reports_the_chosen_error_after_the_load_time() {
        let player = SimPlayer::new(quiet());
        player.set_load_failure(Some(LoadError::Mismatch("another track".into())));
        let started = Instant::now();
        let error = player.load(&request(0)).await.expect_err("fails");
        assert_eq!(error, LoadError::Mismatch("another track".into()));
        assert_eq!(started.elapsed(), Duration::from_millis(300));
        assert_eq!(player.observe().state, PlayerState::Idle);
        player.set_load_failure(None);
        player.load(&request(0)).await.expect("works again");
    }

    #[tokio::test(start_paused = true)]
    async fn an_id_that_is_not_an_id_is_unavailable() {
        let player = SimPlayer::new(quiet());
        let mut bad = request(0);
        bad.id = "a b".into();
        assert!(matches!(player.load(&bad).await, Err(LoadError::Unavailable(_))));
    }

    #[tokio::test(start_paused = true)]
    async fn rejected_commands_fail_without_effect() {
        let player = loaded(quiet()).await;
        player.set_commands_rejected(true);
        assert!(matches!(player.play().await, Err(CommandError::Rejected(_))));
        assert!(matches!(player.seek(5).await, Err(CommandError::Rejected(_))));
        assert!(matches!(player.load(&request(0)).await, Err(LoadError::Player(_))));
        assert_eq!(player.observe().state, PlayerState::Paused);
        player.set_commands_rejected(false);
        player.play().await.expect("play");
    }

    #[tokio::test(start_paused = true)]
    async fn an_absent_player_has_nothing() {
        let player = loaded(quiet()).await;
        player.set_absent(true);
        assert_eq!(player.observe().state, PlayerState::Absent);
        assert!(player.observe().track.is_none());
        assert_eq!(player.play().await, Err(CommandError::NoPlayer));
        assert_eq!(player.volume().await, None);
        assert!(matches!(player.load(&request(0)).await, Err(LoadError::Player(_))));
        player.set_absent(false);
        assert_eq!(player.observe().state, PlayerState::Idle);
    }

    #[tokio::test(start_paused = true)]
    async fn the_listener_can_act_on_the_player() {
        let player = loaded(SimConfig { start_latency: Duration::ZERO, ..quiet() }).await;
        let mut rx = player.watch();
        rx.borrow_and_update();

        player.user_play();
        assert!(rx.has_changed().expect("alive"));
        assert_eq!(rx.borrow_and_update().state, PlayerState::Playing);

        sleep(Duration::from_secs(2)).await;
        player.user_pause();
        let seen = rx.borrow_and_update().clone();
        assert_eq!(seen.state, PlayerState::Paused);
        assert_eq!(seen.position.map(|p| p.ms), Some(12_000));

        player.user_seek(90_000);
        assert_eq!(rx.borrow_and_update().position.map(|p| p.ms), Some(90_000));

        player.user_next();
        let seen = rx.borrow_and_update().clone();
        assert_eq!(seen.state, PlayerState::Playing);
        assert_eq!(seen.track.map(|t| t.title), Some("Other track 1".to_string()));
        assert_eq!(seen.position.map(|p| p.ms), Some(0));
    }

    #[tokio::test(start_paused = true)]
    async fn every_publication_counts() {
        let player = loaded(quiet()).await;
        let a = player.observe().changed;
        player.user_seek(5);
        player.user_seek(5);
        assert_eq!(player.observe().changed, a + 2);
    }

    #[tokio::test(start_paused = true)]
    async fn volume_is_kept_and_checked() {
        let player = SimPlayer::new(quiet());
        assert_eq!(player.volume().await, Some(1.0));
        player.set_volume(0.25).await.expect("set");
        assert_eq!(player.volume().await, Some(0.25));
        assert!(matches!(player.set_volume(1.5).await, Err(CommandError::Invalid(_))));
        assert!(matches!(player.set_volume(f32::NAN).await, Err(CommandError::Invalid(_))));
    }

    #[tokio::test(start_paused = true)]
    async fn a_mute_leaves_playback_and_volume_alone() {
        let player = SimPlayer::new(quiet());
        player.set_volume(0.4).await.expect("set");
        assert!(!player.muted());
        player.set_muted(true).await.expect("mute");
        assert!(player.muted());
        assert_eq!(player.volume().await, Some(0.4), "the level is kept under the mute");
        player.set_muted(false).await.expect("unmute");
        assert!(!player.muted());
        assert_eq!(player.volume().await, Some(0.4));
    }
}
