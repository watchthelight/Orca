// <wtl> project: orca | file: crates/transport/src/lib.rs | author: watchthelight </wtl>
//! The encrypted link between two Orca instances, and the invitations that open it.
//!
//! The contract is in `docs/architecture/engine.md`, "Transport contract". The design is in
//! `docs/architecture/transport.md` and `docs/architecture/invitations.md`.
//!
//! - [`PodListener`] is the host's endpoint. It makes invitations (a link, or a code with a
//!   doorbell), reads the first frame of every connection itself, and hands out [`Incoming`].
//! - [`GuestEndpoint`] is the guest's endpoint. It dials with a code, a link or a ticket, and
//!   dials again with the key it was admitted with.
//! - [`Link`] is one end of the connection once it exists: frames on one reliable stream,
//!   datagrams, path information. [`memory_pair`] makes two ends in memory for tests.
//!
//! Nothing here opens a port on a router or changes a firewall. Nothing here logs a code, a
//! secret, a proof or a ticket, and no `Debug` output shows one.

mod config;
mod doorbell;
mod error;
mod gate;
mod guest;
mod invites;
mod iroh_link;
mod link;
mod listener;
mod lookup;
mod memory;
mod net;
mod path;

#[cfg(all(test, feature = "relay-tests"))]
mod private_relay;

use std::time::Duration;

pub use config::{Config, Relays};
pub use error::{Closed, DialError, LinkError, TransportError};
pub use guest::{Dialed, GuestEndpoint, HostAddress};
pub use link::Link;
pub use listener::{Admission, Incoming, Notice, PodListener};
pub use memory::{Conditions, Direction, MemoryControl, memory_pair};
pub use path::{PathKind, PathReport, classify_ip};

/// QUIC keep-alive: how often an idle link sends a packet. Keeps NAT mappings open and makes a
/// dead path visible quickly.
pub const KEEP_ALIVE: Duration = Duration::from_secs(2);
/// QUIC idle timeout: after this long without a packet the link is lost.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(12);
/// Give a host time to connect to a more distant relay before it makes its first invitation.
pub const HOST_RELAY_WAIT: Duration = Duration::from_secs(8);
/// Largest datagram this crate sends.
pub const MAX_DATAGRAM: usize = 1200;

/// How long a one-time pass from the doorbell stays good.
pub const PASS_LIFETIME: Duration = Duration::from_secs(60);
/// How long an invitation link stays good at most.
pub const LINK_LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);
/// Wrong proofs at the doorbell before the code is burned.
pub const DOORBELL_FAILURES: u32 = 3;
/// Wrong admission proofs at the Pod endpoint before every invitation is revoked.
pub const ADMISSION_FAILURES: u32 = 5;
/// New connections one endpoint accepts in any window of `CONNECTION_WINDOW`.
pub const CONNECTIONS_PER_WINDOW: usize = 10;
/// The window of `CONNECTIONS_PER_WINDOW`.
pub const CONNECTION_WINDOW: Duration = Duration::from_secs(10);
/// Connections that have not been admitted yet, at once.
pub const MAX_UNADMITTED: usize = 4;
/// Time allowed between connecting and sending the proof or the hello.
pub const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(5);
