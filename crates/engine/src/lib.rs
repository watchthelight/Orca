// <wtl> project: orca | file: crates/engine/src/lib.rs | author: watchthelight </wtl>
//! One side of a Pod as a running task.
//!
//! `orca-session` decides what happens in a Pod and never touches a clock, a socket or a
//! player. This crate gives it those: a [`Pod`] is a task that owns one side's session, reads
//! the only clock, carries messages over the link, runs the player, asks the catalog, and
//! publishes what the interface shows. A rule about the Pod that is found here is in the wrong
//! place.
//!
//! The link is reached through three small traits ([`Entrance`], [`Caller`], [`Dialer`]) so that
//! the same engine runs over the real transport and over [`MemoryNet`], where two engines meet
//! inside one test.
//!
//! See `docs/architecture/engine.md`.

mod asked;
mod clock;
mod command;
mod core;
mod deck;
mod event;
mod guest;
mod host;
mod library;
mod memory;
mod net;
mod pace;
mod pod;
mod utc;
mod view;
mod wire;

pub use asked::{HasView, WhoHas};
pub use clock::Clock;
pub use command::{Command, Refusal};
pub use memory::{MEMORY_HOST_KEY, MemoryDialer, MemoryEntrance, MemoryNet};
pub use net::{Caller, Dialer, Entrance};
pub use pod::{CODE_LIFETIME, GuestSetup, HostSetup, Maker, Pod, StartError};
pub use view::{
    AskingView, CanOffer, ClockView, DialFailure, FollowView, Happening, HistoryEntry,
    InvitationView, InviteNotice, ItemView, Lookup, Mine, OfferOutcome, OfferPast, OtherRecording,
    Over, PathKindView, PathView, PictureView, PingView, PlaybackView, PlayerView, PodState,
    PodView, QueueView, Role, SeatStatus, Showing, Stage, Telemetry,
};
