// <wtl> project: orca | file: crates/engine/src/pod.rs | author: watchthelight </wtl>
//! The handle on a running side of a Pod.

use std::{future::Future, pin::Pin, sync::Arc, time::Duration};

use orca_catalog::Resolver;
use orca_players::Player;
use orca_protocol::{
    Avatar, Invalid, Permissions, PictureBytes, PodId, Profile, ProviderKind, Validate,
    invite::Invitation,
};
use orca_session::{GuestConfig, GuestSide, HostConfig, HostSide};
use orca_sync::{ClockConfig, Tuning};
use orca_transport::{HostAddress, TransportError};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, watch};

use crate::{
    command::{Command, Refusal},
    core::{Core, Inbox, channels},
    event::Request,
    guest, host,
    library::Library,
    net::{Dialer, Entrance},
    view::{PodView, Role, Telemetry},
};

/// Makes what a side needs for the role it does not have yet, at the moment a Pod changes
/// hands and not before (minor 8, docs/decisions/0024-handing-the-pod-to-a-guest.md): the
/// door of a guest who said yes to hosting, or the endpoint of a host who becomes a guest.
/// Nothing is bound and nothing listens until it is called.
pub struct Maker<T: ?Sized>(Arc<MakerFn<T>>);

type MakerFn<T> =
    dyn Fn() -> Pin<Box<dyn Future<Output = Result<Arc<T>, TransportError>> + Send>> + Send + Sync;

impl<T: ?Sized> Maker<T> {
    /// A maker that calls `make` each time one is needed.
    pub fn new<F, Fut>(make: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Arc<T>, TransportError>> + Send + 'static,
    {
        Self(Arc::new(move || Box::pin(make())))
    }

    pub(crate) fn make(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<Arc<T>, TransportError>> + Send>> {
        (self.0)()
    }
}

impl<T: ?Sized> Clone for Maker<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T: ?Sized> std::fmt::Debug for Maker<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Maker(..)")
    }
}

/// What a side keeps for the role it may get when the Pod changes hands.
#[derive(Clone, Debug)]
pub(crate) struct Roles {
    /// A door for the others, for a guest who takes the Pod.
    pub(crate) entrance: Option<Maker<dyn Entrance>>,
    /// An endpoint to dial with, for a host who hands the Pod on.
    pub(crate) dialer: Option<Maker<dyn Dialer>>,
    /// Name and version of this build, for `hello`.
    pub(crate) app: String,
    pub(crate) code_lifetime: Duration,
    pub(crate) seed: u64,
}

/// What a side does next.
pub(crate) enum Next {
    /// The Pod is over for this side.
    Over,
    /// Host the Pod.
    Host {
        core: Box<Core>,
        side: Box<HostSide>,
        entrance: Arc<dyn Entrance>,
        inbox: Inbox,
        /// The Pod was taken over from its host a moment ago.
        taken: bool,
    },
    /// Be a guest in the Pod.
    Guest {
        core: Box<Core>,
        side: Box<GuestSide>,
        dialer: Arc<dyn Dialer>,
        start: guest::Start,
        inbox: Inbox,
    },
}

/// Runs one side of a Pod through every role it holds, until the Pod is over for it.
async fn life(mut next: Next, roles: Roles) {
    loop {
        next = match next {
            Next::Over => return,
            Next::Host { core, side, entrance, inbox, taken } => {
                host::run(*core, *side, entrance, roles.clone(), inbox, taken).await
            }
            Next::Guest { core, side, dialer, start, inbox } => {
                guest::run(*core, *side, dialer, start, roles.clone(), inbox).await
            }
        };
    }
}

/// Where a guest that held a seat finds the host again.
pub(crate) fn address_of(host: &orca_protocol::HostAt) -> HostAddress {
    HostAddress { key: host.key.0, relay: host.relay.clone() }
}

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
    /// Whether new guests need approval for both links and codes.
    pub confirm_everyone: bool,
    /// What the guest may do.
    pub permissions: Permissions,
    /// The host's picture: an encoded WebP file of at most 32 KiB. One that breaks the rules
    /// of the protocol is treated as no picture and not sent.
    pub picture: Option<Vec<u8>>,
    /// This side's Orca id, told to the others in the Pod so they can offer friendship and
    /// count time together (docs/decisions/0014-friends-presence-and-listed-pods.md).
    pub orca_id: Option<String>,
    /// Name and version of this build, for the `hello` of a host that became a guest.
    pub app: String,
    /// How this side gets an endpoint to dial with when it hands the Pod to a guest (minor 8).
    /// Without one the Pod cannot be handed on, and the interface says so.
    pub next_dialer: Option<Maker<dyn Dialer>>,
    /// How this side gets a door again when a Pod it handed on is offered back to it.
    pub next_entrance: Option<Maker<dyn Entrance>>,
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
    /// How this side gets a door for the others when the host offers it the Pod and the
    /// listener says yes (minor 8). It is called then and not before. Without one this side
    /// cannot take a Pod over.
    pub next_entrance: Option<Maker<dyn Entrance>>,
    /// How this side gets an endpoint to dial with when it has taken a Pod over and hands it
    /// on in its turn.
    pub next_dialer: Option<Maker<dyn Dialer>>,
    /// Where the shuffle starts drawing once this side hosts.
    pub seed: u64,
    /// How long a Pod code works once this side hosts.
    pub code_lifetime: Duration,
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
        let roles = Roles {
            entrance: setup.next_entrance,
            dialer: setup.next_dialer,
            app: setup.app,
            code_lifetime: setup.code_lifetime,
            seed: setup.seed,
        };
        let start = Next::Host {
            core: Box::new(core),
            side: Box::new(side),
            entrance: setup.entrance,
            inbox,
            taken: false,
        };
        tokio::spawn(life(start, roles));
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
            app: setup.app.clone(),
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
        let roles = Roles {
            entrance: setup.next_entrance,
            dialer: setup.next_dialer,
            app: setup.app,
            code_lifetime: setup.code_lifetime,
            seed: setup.seed,
        };
        let start = Next::Guest {
            core: Box::new(core),
            side: Box::new(side),
            dialer: setup.dialer,
            start: guest::Start::Invitation(invitation),
            inbox,
        };
        tokio::spawn(life(start, roles));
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
        self.request(command, None).await
    }

    /// Append a single track and return its identity for confirmation in the host view.
    /// A no-op can also succeed. Check the item id before consuming an external entry.
    pub async fn append(
        &self,
        track: orca_protocol::Track,
    ) -> Result<orca_protocol::ItemId, Refusal> {
        let id = orca_protocol::ItemId::random();
        let command =
            Command::Add { tracks: vec![track], place: orca_protocol::Place::End, note: None };
        self.request(command, Some(id)).await?;
        Ok(id)
    }

    async fn request(
        &self,
        command: Command,
        addition: Option<orca_protocol::ItemId>,
    ) -> Result<(), Refusal> {
        let (reply, answer) = oneshot::channel();
        self.requests.send(Request { command, reply, addition }).map_err(|_| Refusal::Over)?;
        answer.await.unwrap_or(Err(Refusal::Over))
    }

    /// Waits until this side has ended and let go of its player and its link.
    pub async fn ended(&self) {
        let mut view = self.view.clone();
        while view.changed().await.is_ok() {}
    }
}
