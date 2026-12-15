// <wtl> project: orca | file: crates/players/src/types.rs | author: watchthelight </wtl>
//! The player contract: what a player reports, what it is asked to do, and how that fails.

use std::time::Duration;

use async_trait::async_trait;
use orca_protocol::{Capability, LoadFailure, PlayerState, ProviderKind};
use thiserror::Error;
use tokio::sync::watch;
// The clock is tokio's, so tests under `tokio::time::pause()` control it. Outside a paused test it
// is the same monotonic clock as `std::time::Instant`.
use tokio::time::Instant;

/// A track as the player reports it.
///
/// The media controls publish one artist string for the whole track, so `artists` holds that
/// string as its only element. The player's own track id is not published through them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedTrack {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    /// Length in milliseconds as the player reports it. A TIDAL account in preview mode reports
    /// 30 s or 60 s for a longer track.
    pub duration_ms: u32,
}

/// A position the player published, and when it did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub ms: u32,
    /// When the player published it.
    pub at: Instant,
}

/// What a player shows at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    pub state: PlayerState,
    pub track: Option<ObservedTrack>,
    /// What the player last published.
    pub position: Option<Position>,
    /// Counts publications, so a watcher can tell two apart.
    pub changed: u64,
}

impl Observation {
    /// An observation with nothing but a state.
    pub fn new(state: PlayerState) -> Self {
        Self { state, track: None, position: None, changed: 0 }
    }

    /// Where the player is now: the published position, carried forward while it plays. Never
    /// past the end of the track when the length is known.
    pub fn position_at(&self, now: Instant) -> Option<u32> {
        let published = self.position?;
        let mut ms = u64::from(published.ms);
        if self.state == PlayerState::Playing {
            ms += now.saturating_duration_since(published.at).as_millis() as u64;
        }
        if let Some(track) = self.track.as_ref().filter(|t| t.duration_ms > 0) {
            ms = ms.min(u64::from(track.duration_ms));
        }
        Some(ms.min(u64::from(u32::MAX)) as u32)
    }
}

/// What a loaded track must look like. Taken from the catalog's answer for this player's service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expect {
    pub title: String,
    pub artists: Vec<String>,
    pub duration_ms: u32,
}

/// One request to load a track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadRequest {
    /// The provider's track id.
    pub id: String,
    /// TIDAL: `next` presses after the album starts. Spotify: 0.
    pub steps: u32,
    /// Where to hold it.
    pub start_ms: u32,
    /// Title, artists and duration, to tell a wrong track.
    pub expect: Expect,
}

/// A load that worked.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// How long the load took, from the call to held and paused.
    pub took: Duration,
    /// The track the player holds.
    pub track: ObservedTrack,
    /// The player plays an excerpt of about 30 s or 60 s of a longer track (TIDAL in preview
    /// mode). The title matched, the length did not.
    pub preview: bool,
    /// Where the player holds the track, as read back. Differs from `start_ms` when the request
    /// reached past the end of a preview.
    pub position_ms: u32,
    /// Whether the window that had focus before the load has it again. `None` when nothing was
    /// tried, for example for the simulated player.
    pub focus_restored: Option<bool>,
}

/// Why a load failed. Maps onto [`LoadFailure`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LoadError {
    /// The player is closed, cannot be controlled, or refused a command.
    #[error("player: {0}")]
    Player(String),
    /// The player did not get there in time.
    #[error("the player did not load the track in time")]
    Timeout,
    /// The player loaded something other than the wanted track.
    #[error("the player loaded something else: {0}")]
    Mismatch(String),
    /// The id cannot be loaded: it is malformed, or the service does not have the track.
    #[error("unavailable: {0}")]
    Unavailable(String),
}

impl From<LoadError> for LoadFailure {
    fn from(error: LoadError) -> Self {
        match error {
            LoadError::Player(_) => Self::Player,
            LoadError::Timeout => Self::Timeout,
            LoadError::Mismatch(_) => Self::Mismatch,
            LoadError::Unavailable(_) => Self::Unavailable,
        }
    }
}

/// Why a command failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CommandError {
    /// There is no player to give the command to.
    #[error("no player is reachable")]
    NoPlayer,
    /// The player refused the command.
    #[error("the player refused: {0}")]
    Rejected(String),
    /// This player cannot do that.
    #[error("not supported: {0}")]
    Unsupported(String),
    /// The player did not do it, or did not confirm it, in time.
    #[error("the player did not confirm in time")]
    Timeout,
    /// The request itself is wrong, for example a volume outside 0 to 1.
    #[error("invalid request: {0}")]
    Invalid(String),
    /// The system call failed.
    #[error("system call failed: {0}")]
    Failed(String),
}

/// A music player the engine can watch and steer.
#[async_trait]
pub trait Player: Send + Sync + std::fmt::Debug {
    fn provider(&self) -> ProviderKind;
    /// What really works for this player right now. Nothing, when there is no player.
    fn capabilities(&self) -> Vec<Capability>;
    fn observe(&self) -> Observation;
    fn watch(&self) -> watch::Receiver<Observation>;
    /// Loads exactly this track and leaves it paused at `start_ms`, silent on the way there.
    async fn load(&self, request: &LoadRequest) -> Result<Loaded, LoadError>;
    async fn play(&self) -> Result<(), CommandError>;
    async fn pause(&self) -> Result<(), CommandError>;
    async fn seek(&self, position_ms: u32) -> Result<(), CommandError>;
    /// The player's volume, 0.0 to 1.0: its own slider through its page, or else its level in
    /// the Windows mixer.
    async fn volume(&self) -> Option<f32>;
    async fn set_volume(&self, level: f32) -> Result<(), CommandError>;
    /// Whether the listener holds this player muted on this computer.
    fn muted(&self) -> bool;
    /// Mutes or unmutes this player on this computer only, in the Windows mixer. The player
    /// goes on playing, on the Pod's timeline, and its own volume is left as it is. A held mute
    /// outlasts loads and covers sessions the player opens later.
    async fn set_muted(&self, muted: bool) -> Result<(), CommandError>;
    /// Whether the player plays an advertisement in front of the track now (YouTube Music
    /// without Premium). The Pod waits for it and tells everyone.
    fn advert(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u32, state: PlayerState, now: Instant) -> Observation {
        Observation {
            state,
            track: Some(ObservedTrack {
                title: "t".into(),
                artists: vec![],
                album: None,
                duration_ms: 10_000,
            }),
            position: Some(Position { ms, at: now }),
            changed: 1,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn position_carries_forward_only_while_playing() {
        let start = Instant::now();
        let playing = at(1_000, PlayerState::Playing, start);
        let paused = at(1_000, PlayerState::Paused, start);
        let later = start + Duration::from_millis(2_500);
        assert_eq!(playing.position_at(later), Some(3_500));
        assert_eq!(paused.position_at(later), Some(1_000));
        assert_eq!(playing.position_at(start), Some(1_000));
    }

    #[tokio::test(start_paused = true)]
    async fn position_stops_at_the_end_and_never_goes_back() {
        let start = Instant::now();
        let playing = at(9_000, PlayerState::Playing, start + Duration::from_secs(1));
        assert_eq!(playing.position_at(start + Duration::from_secs(30)), Some(10_000));
        // A publication stamped in the future of `now` gives its own value, not less.
        assert_eq!(playing.position_at(start), Some(9_000));
    }

    #[test]
    fn no_position_no_answer() {
        assert_eq!(Observation::new(PlayerState::Absent).position_at(Instant::now()), None);
    }

    #[test]
    fn load_errors_map_to_protocol_failures() {
        assert_eq!(LoadFailure::from(LoadError::Player("x".into())), LoadFailure::Player);
        assert_eq!(LoadFailure::from(LoadError::Timeout), LoadFailure::Timeout);
        assert_eq!(LoadFailure::from(LoadError::Mismatch("x".into())), LoadFailure::Mismatch);
        assert_eq!(LoadFailure::from(LoadError::Unavailable("x".into())), LoadFailure::Unavailable);
    }
}
