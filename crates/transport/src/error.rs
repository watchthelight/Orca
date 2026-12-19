// <wtl> project: orca | file: crates/transport/src/error.rs | author: watchthelight </wtl>
//! Error types of the transport. None of them carries a code, a secret, a proof or a ticket.

use thiserror::Error;

/// Why a link ended, as seen from one end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// The other side closed the link, with this code (`orca_protocol::close`).
    Peer(u32),
    /// This side closed the link, with this code.
    Local(u32),
    /// Nobody closed it: no packet arrived for the idle timeout, or the path is gone.
    Lost,
}

/// A link operation failed.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum LinkError {
    /// The link is over.
    #[error("the link is closed ({0:?})")]
    Closed(Closed),
    /// The peer sent something that breaks the framing rules. The link was closed with
    /// `close::VIOLATION`.
    #[error("the peer broke the framing rules: {0}")]
    Frame(String),
    /// The frame handed to `send` is not a whole frame as `orca_protocol::frame::encode` makes
    /// it, or it is over the limit for this side.
    #[error("not a sendable frame: {0}")]
    BadFrame(String),
    /// The datagram is longer than a datagram may be.
    #[error("datagram of {len} bytes is over the limit of {max}")]
    DatagramTooLarge {
        /// Bytes offered.
        len: usize,
        /// Bytes allowed on this link right now.
        max: usize,
    },
    /// This connection cannot carry datagrams.
    #[error("this connection carries no datagrams")]
    DatagramsUnavailable,
}

/// The endpoint or the listener could not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum TransportError {
    /// The configuration cannot work.
    #[error("unusable transport configuration: {0}")]
    Config(String),
    /// The endpoint could not be started.
    #[error("could not start the endpoint: {0}")]
    Bind(String),
    /// The operating system gave no random bytes.
    #[error("the operating system's random generator failed")]
    Random,
    /// A guest holds the seat. Release it before inviting someone else.
    #[error("a guest holds the seat")]
    SeatTaken,
    /// The listener is closed.
    #[error("the listener is closed")]
    Closed,
    /// The code could not be stretched.
    #[error("could not stretch the code: {0}")]
    Stretch(String),
    /// The invitation could not be written.
    #[error("could not make the invitation: {0}")]
    Invitation(String),
}

/// A guest could not reach the Pod.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum DialError {
    /// The public relay in the invitation failed the HTTPS check and no
    /// other route reached that Pod.
    #[error("could not reach the Pod through a shared relay")]
    NoSharedRelay,
    /// Nothing answered at the host's address: it is offline, or the network blocks the way.
    #[error("the Pod could not be reached: {0}")]
    Unreachable(String),
    /// The connection took too long.
    #[error("the Pod did not answer in time")]
    Timeout,
    /// No doorbell answered to this code on any of the three days, or the doorbell closed the
    /// connection. The doorbell never says which: a wrong code, an expired one and a burned one
    /// look the same.
    #[error("that code is wrong or no longer valid")]
    CodeRejected,
    /// The host closed the connection while it was being set up.
    #[error("the host closed the connection")]
    Refused,
    /// Something on this machine failed: stretching the code, the endpoint, the exporter.
    #[error("local failure: {0}")]
    Local(String),
}
