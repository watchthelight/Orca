// <wtl> project: orca | file: crates/engine/src/pod.rs | author: watchthelight </wtl>
//! The handle on a running side of a Pod.

use std::{sync::Arc, time::Duration};

use orca_catalog::Resolver;
use orca_players::Player;
use orca_protocol::{
    Avatar, Invalid, Permissions, PictureBytes, PodId, Profile, ProviderKind, Validate,
    invite::Invitation,
};
use orca_session::{GuestConfig, GuestSide, HostConfig, HostSide};
use orca_sync::{ClockConfig, Tuning};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, watch};

use crate::{
    command::{Command, Refusal},
    core::{Core, channels},
    event::Request,
    guest, host,
    library::Library,
    net::{Dialer, Entrance},
    view::{PodView, Role, Telemetry},
};

/// How long a Pod code works unless the setup says otherwise.
pub const CODE_LIFETIME: Duration = Duration::from_secs(600);

/// Why a side of a Pod could not be started.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum StartError {
    /// The player and the catalog belong to different music services.
    #[error("the player is {player:?} and the catalog is {catalog:?}")]
    WrongService {
        /// The player's service.
        player: ProviderKind,
        /// The catalog's service.
        catalog: ProviderKind,
    },
    /// The name or the picture breaks a limit of the protocol.
    #[error("the profile is not valid: {0}")]
    Profile(#[from] Invalid),
}

/// What the host's side is started with.
#[derive(Debug)]
pub struct HostSetup {
    /// The host's display name.
    pub name: String,
    /// The host's picture.
    pub avatar: Avatar,
    /// The host's player.
    pub player: Arc<dyn Player>,
    /// The catalog of the same music service.
    pub resolver: Arc<Resolver>,
    /// Where guests arrive.
    pub entrance: Arc<dyn Entrance>,
    /// How the player is kept on the timeline.
    pub tuning: Tuning,
    /// The time this player takes from play to sound, in milliseconds, until it has been
    /// measured in this Pod.
    pub start_delay_guess_ms: Option<i32>,
    /// The same for the first start of a track the player has only just loaded, where that is
    /// known to differ.
    pub first_start_delay_guess_ms: Option<i32>,
    /// The time this player takes to act on a seek while it plays, in milliseconds, until a
    /// seek has been judged in this Pod.
    pub seek_lead_guess_ms: Option<i32>,
    /// Where the shuffle starts drawing.
    pub seed: u64,
    /// How long a Pod code works.
    pub code_lifetime: Duration,
    /// Whether a join by link also needs the host's yes.
    pub confirm_everyone: bool,
    /// What the guest may do.
    pub permissions: Permissions,
    /// The host's picture: an encoded WebP file of at most 32 KiB. One that breaks the rules
    /// of the protocol is treated as no picture and not sent.
    pub picture: Option<Vec<u8>>,
    /// This side's Orca id, told to the others in the Pod so they can offer friendship and
    /// count time together (docs/decisions/0014-friends-presence-and-listed-pods.md).
    pub orca_id: Option<String>,
}

/// What the guest's side is started with.
#[derive(Debug)]
pub struct GuestSetup {
    /// The guest's display name.
    pub name: String,
    /// The guest's picture.
    pub avatar: Avatar,
    /// Name and version of this build, for the host's inspector.
    pub app: String,
    /// The guest's player.
    pub player: Arc<dyn Player>,
    /// The catalog of the same music service.
    pub resolver: Arc<Resolver>,
    /// How the host is reached.
    pub dialer: Arc<dyn Dialer>,
    /// How the player is kept on the timeline.
    pub tuning: Tuning,
    /// The time this player takes from play to sound, in milliseconds, until it has been
    /// measured in this Pod.
    pub start_delay_guess_ms: Option<i32>,
    /// The same for the first start of a track the player has only just loaded, where that is
    /// known to differ.
    pub first_start_delay_guess_ms: Option<i32>,
    /// The time this player takes to act on a seek while it plays, in milliseconds, until a
    /// seek has been judged in this Pod.
    pub seek_lead_guess_ms: Option<i32>,
    /// The guest's picture: an encoded WebP file of at most 32 KiB. One that breaks the rules
    /// of the protocol is treated as no picture and not sent.
    pub picture: Option<Vec<u8>>,
    /// This side's Orca id, told to the others in the Pod so they can offer friendship and
    /// count time together (docs/decisions/0014-friends-presence-and-listed-pods.md).
    pub orca_id: Option<String>,
}

/// One side of a Pod, running in its own task. Every clone is the same Pod. When the last one
/// is dropped the host's side ends the Pod and the guest's side leaves it.
#[derive(Clone, Debug)]
pub struct Pod {
    requests: mpsc::UnboundedSender<Request>,
    view: watch::Receiver<PodView>,
    telemetry: watch::Receiver<Telemetry>,
}

fn profile(
    name: String,
    avatar: Avatar,
    player: &Arc<dyn Player>,
    orca_id: Option<String>,
) -> Result<Profile, StartError> {
    let profile =
        Profile { name, avatar, provider: player.provider(), caps: player.capabilities(), orca_id };
    profile.validate()?;
    Ok(profile)
}

fn same_service(player: &Arc<dyn Player>, resolver: &Resolver) -> Result<(), StartError> {
    let (player, catalog) = (player.provider(), resolver.provider());
    if player == catalog { Ok(()) } else { Err(StartError::WrongService { player, catalog }) }
}

impl Pod {
    /// Creates a Pod and runs its host side. Call it inside a tokio runtime.
    pub fn host(setup: HostSetup) -> Result<Self, StartError> {
        same_service(&setup.player, &setup.resolver)?;
        let profile = profile(setup.name, setup.avatar, &setup.player, setup.orca_id)?;
        let tuning = setup.tuning.clamped();
        let (sink, requests, inbox) = channels();
        let library = Library::new(setup.resolver, Arc::clone(&sink), false);
        let (mut core, view, telemetry) =
            Core::start(Role::Host, profile.clone(), setup.player, library, tuning, sink);
        let created = core.clock.started_unix_ms();
        let mut config = HostConfig::new(PodId::random(), created, profile, setup.seed);
        config.confirm_everyone = setup.confirm_everyone;
        config.permissions = setup.permissions;
        config.picture = setup.picture.and_then(|bytes| PictureBytes::new(bytes).ok());
        let now = core.now();
        let mut side = HostSide::new(config, tuning, now);
        if let Some(guess) = setup.start_delay_guess_ms {
            side.set_start_delay_guess(guess);
        }
        if let Some(guess) = setup.first_start_delay_guess_ms {
            side.set_first_start_delay_guess(guess);
        }
        if let Some(guess) = setup.seek_lead_guess_ms {
            side.set_seek_lead_guess(guess);
        }
        tokio::spawn(host::run(core, side, setup.entrance, setup.code_lifetime, inbox));
        Ok(Self { requests, view, telemetry })
    }

    /// Joins the Pod an invitation names and runs the guest's side. Call it inside a tokio
    /// runtime. Whether the host was reached and let the guest in shows in the view.
    pub fn join(setup: GuestSetup, invitation: Invitation) -> Result<Self, StartError> {
        same_service(&setup.player, &setup.resolver)?;
        let profile = profile(setup.name, setup.avatar, &setup.player, setup.orca_id)?;
        let tuning = setup.tuning.clamped();
        let (sink, requests, inbox) = channels();
        let library = Library::new(setup.resolver, Arc::clone(&sink), true);
        let (core, view, telemetry) =
            Core::start(Role::Guest, profile.clone(), setup.player, library, tuning, sink);
        let config = GuestConfig {
            app: setup.app,
            profile,
            clock: ClockConfig::default(),
            started_unix_ms: core.clock.started_unix_ms(),
            picture: setup.picture.and_then(|bytes| PictureBytes::new(bytes).ok()),
        };
        let mut side = GuestSide::new(config, tuning);
        if let Some(guess) = setup.start_delay_guess_ms {
            side.set_start_delay_guess(guess);
        }
        if let Some(guess) = setup.first_start_delay_guess_ms {
            side.set_first_start_delay_guess(guess);
        }
        if let Some(guess) = setup.seek_lead_guess_ms {
            side.set_seek_lead_guess(guess);
        }
        tokio::spawn(guest::run(core, side, setup.dialer, invitation, inbox));
        Ok(Self { requests, view, telemetry })
    }

    /// The Pod as the interface shows it. A new value is published whenever something about it
    /// changes, and once a second while it plays.
    pub fn view(&self) -> watch::Receiver<PodView> {
        self.view.clone()
    }

    /// The inspector's numbers, read about once a second.
    pub fn telemetry(&self) -> watch::Receiver<Telemetry> {
        self.telemetry.clone()
    }

    /// Asks this side to do something. On the guest's side most requests are the host's to
    /// decide, and the answer comes when the host has decided.
    pub async fn command(&self, command: Command) -> Result<(), Refusal> {
        let (reply, answer) = oneshot::channel();
        self.requests.send(Request { command, reply }).map_err(|_| Refusal::Over)?;
        answer.await.unwrap_or(Err(Refusal::Over))
    }

    /// Waits until this side has ended and let go of its player and its link.
    pub async fn ended(&self) {
        let mut view = self.view.clone();
        while view.changed().await.is_ok() {}
    }
}
