// <wtl> project: orca | file: crates/engine/src/net.rs | author: watchthelight </wtl>
//! What an engine needs of the network.
//!
//! The host's listener and the guest's endpoint are iroh endpoints, and a test cannot make one
//! without sockets and real time. The engine therefore talks to these three traits. The transport
//! crate's types implement them here, and [`crate::MemoryNet`] implements them over
//! `orca_transport::memory_pair`, so the same host and guest tasks run in a test on paused time.

use std::time::Duration;

use async_trait::async_trait;
use orca_protocol::{
    Hello, HostAt, PeerKey, RefuseReason,
    invite::{Code, Invitation},
};
use orca_transport::{
    Admission, DialError, Dialed, GuestEndpoint, HostAddress, Incoming, Link, Notice, PodListener,
    TransportError,
};
use tokio::sync::mpsc;

/// A connection that sent `hello` and waits for the session's decision.
#[async_trait]
pub trait Caller: Send + std::fmt::Debug {
    /// The key the guest connected with.
    fn remote_key(&self) -> [u8; 32];
    /// The guest's first message.
    fn hello(&self) -> &Hello;
    /// Four digits both sides can compare.
    fn match_number(&self) -> u16;
    /// Checks the proof in `hello` against the open invitations. Called once, and only when the
    /// session reaches that rule.
    fn check_admission(&mut self) -> Admission;
    /// Takes the connection as a link.
    fn accept(self: Box<Self>) -> Link;
    /// Sends `refused` and closes the connection.
    async fn refuse(self: Box<Self>, reason: RefuseReason);
}

/// The host's door: where callers arrive and invitations are made.
#[async_trait]
pub trait Entrance: Send + Sync + std::fmt::Debug {
    /// The next connection that sent a well-formed `hello`. `None` when closed.
    async fn accept(&self) -> Option<Box<dyn Caller>>;
    /// A guest was let in: forget the invitations that brought it. With both seats taken, only
    /// the guests' keys get through.
    fn admitted(&self, key: [u8; 32]);
    /// The seat of the guest with this key is free again.
    fn release_seat(&self, key: [u8; 32]);
    /// Makes the invitation link. A second call replaces the first link.
    fn open_link(&self) -> Result<String, TransportError>;
    /// Draws a code that works for `lifetime`. An older code stops working at once.
    async fn open_code(&self, lifetime: Duration) -> Result<Code, TransportError>;
    /// Every open invitation stops working.
    fn cancel_invitations(&self);
    /// What happens to invitations without anyone asking.
    fn notices(&self) -> mpsc::UnboundedReceiver<Notice>;
    /// Where this door is reached by a guest who already has a seat: its key and the relay to
    /// try first. A Pod that is handed to a guest tells the others this (minor 8).
    fn address(&self) -> HostAt;
    /// Closes the door and every connection.
    async fn close(&self);
}

/// The guest's way to the host.
#[async_trait]
pub trait Dialer: Send + Sync + std::fmt::Debug {
    /// Connects with an invitation.
    async fn dial(&self, invitation: &Invitation) -> Result<Dialed, DialError>;
    /// Connects again, to the seat held for this dialer's key.
    async fn redial(&self, host: &HostAddress) -> Result<Dialed, DialError>;
    /// The key this endpoint connects with.
    fn key(&self) -> [u8; 32];
    /// Closes the endpoint.
    async fn close(&self);
}

#[async_trait]
impl Caller for Incoming {
    fn remote_key(&self) -> [u8; 32] {
        Self::remote_key(self)
    }

    fn hello(&self) -> &Hello {
        Self::hello(self)
    }

    fn match_number(&self) -> u16 {
        Self::match_number(self)
    }

    fn check_admission(&mut self) -> Admission {
        Self::check_admission(self)
    }

    fn accept(self: Box<Self>) -> Link {
        Self::accept(*self)
    }

    async fn refuse(self: Box<Self>, reason: RefuseReason) {
        Self::refuse(*self, reason).await;
    }
}

#[async_trait]
impl Entrance for PodListener {
    async fn accept(&self) -> Option<Box<dyn Caller>> {
        let incoming = Self::accept(self).await?;
        Some(Box::new(incoming))
    }

    fn admitted(&self, key: [u8; 32]) {
        Self::admitted(self, key);
    }

    fn release_seat(&self, key: [u8; 32]) {
        Self::release_seat(self, key);
    }

    fn open_link(&self) -> Result<String, TransportError> {
        Self::open_link(self)
    }

    async fn open_code(&self, lifetime: Duration) -> Result<Code, TransportError> {
        Self::open_code(self, lifetime).await
    }

    fn cancel_invitations(&self) {
        Self::cancel_invitations(self);
    }

    fn notices(&self) -> mpsc::UnboundedReceiver<Notice> {
        Self::notices(self)
    }

    fn address(&self) -> HostAt {
        HostAt { key: PeerKey(Self::key(self)), relay: Self::relay(self) }
    }

    async fn close(&self) {
        Self::close(self).await;
    }
}

#[async_trait]
impl Dialer for GuestEndpoint {
    async fn dial(&self, invitation: &Invitation) -> Result<Dialed, DialError> {
        Self::dial(self, invitation).await
    }

    async fn redial(&self, host: &HostAddress) -> Result<Dialed, DialError> {
        Self::redial(self, host).await
    }

    fn key(&self) -> [u8; 32] {
        Self::key(self)
    }

    async fn close(&self) {
        Self::close(self).await;
    }
}
