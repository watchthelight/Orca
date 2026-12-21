// <wtl> project: orca | file: crates/engine/src/event.rs | author: watchthelight </wtl>
//! What reaches an engine's loop from this machine: the player and the catalog. What comes from
//! the other side of the link is in `wire`, and what the interface asks for is a [`Request`].

use std::sync::Arc;

use orca_catalog::ResolveReport;
use orca_players::Observation;
use orca_protocol::{AvailabilityState, ItemId, ParticipantId, ProviderRef};
use orca_session::{Answer, Observed};
use tokio::sync::oneshot;

use crate::{
    command::{Command, Refusal},
    library::Looked,
};

/// Something that happened on this machine.
#[derive(Debug)]
pub(crate) enum Local {
    /// The player published.
    Saw {
        /// What it published.
        observation: Observation,
        /// The same, as the session takes it.
        seen: Observed,
        /// The player plays an advertisement now.
        advert: bool,
    },
    /// A command for the player ended.
    Done {
        /// The command.
        id: u64,
        /// How it went.
        answer: Answer,
    },
    /// A catalog lookup ended.
    Resolved {
        /// The queue item it was for.
        item: ItemId,
        /// Tells this lookup from an older one for the same item.
        stamp: u64,
        /// What came back. `None` when the lookup did not finish.
        report: Option<ResolveReport>,
    },
    /// The catalog was asked for a track the listener named by hand.
    Attached {
        /// The queue item it is for.
        item: ItemId,
        /// Tells this lookup from an older one for the same item.
        stamp: u64,
        /// The track the listener named.
        link: ProviderRef,
        /// What the catalog said.
        looked: Looked,
    },
    /// This side's catalog was asked about the tracks of someone's question (minor 7).
    Looked {
        /// Whose question.
        asker: ParticipantId,
        /// Which of their questions.
        n: u32,
        /// One state for each track, in the question's order.
        found: Vec<AvailabilityState>,
    },
    /// The player's volume was read.
    Volume(Option<f32>),
    /// Whether the listener holds the player muted on this computer, after a mute or unmute.
    Muted(bool),
}

/// Where the answer to a request goes.
pub(crate) type Reply = oneshot::Sender<Result<(), Refusal>>;

/// A command from the interface with the place its answer goes to.
#[derive(Debug)]
pub(crate) struct Request {
    pub(crate) command: Command,
    /// For a caller that needs to identify its own single addition in the committed queue.
    pub(crate) addition: Option<orca_protocol::ItemId>,
    pub(crate) reply: Reply,
}

/// Where the tasks of an engine put what they find.
pub(crate) type Sink = Arc<dyn Fn(Local) + Send + Sync>;
