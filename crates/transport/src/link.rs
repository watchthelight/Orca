// <wtl> project: orca | file: crates/transport/src/link.rs | author: watchthelight </wtl>
//! The link between host and guest, over iroh or in memory.

use std::{fmt, sync::Arc};

use tokio::sync::watch;

use crate::{
    error::{Closed, LinkError},
    iroh_link::IrohLink,
    memory::MemoryEnd,
    path::PathReport,
};

/// One end of the link between host and guest. Cheap to clone: clones are the same end. When
/// the last clone is dropped the link is closed with `close::NORMAL`.
///
/// It works the same over iroh and in memory (`memory_pair`).
#[derive(Clone)]
pub struct Link {
    pub(crate) repr: Repr,
}

#[derive(Clone)]
pub(crate) enum Repr {
    Iroh(Arc<IrohLink>),
    Memory(MemoryEnd),
}

impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match &self.repr {
            Repr::Iroh(_) => "iroh",
            Repr::Memory(_) => "memory",
        };
        f.debug_struct("Link").field("transport", &kind).finish_non_exhaustive()
    }
}

impl Link {
    pub(crate) fn from_iroh(link: Arc<IrohLink>) -> Self {
        Self { repr: Repr::Iroh(link) }
    }

    /// The public key of the other end.
    pub fn remote_key(&self) -> [u8; 32] {
        match &self.repr {
            Repr::Iroh(link) => link.remote_key(),
            Repr::Memory(link) => link.remote_key(),
        }
    }

    /// Sends one whole frame as `orca_protocol::frame::encode` made it: the length prefix and
    /// the payload. Frames go out in the order they were handed in. The call returns when the
    /// frame is queued, and waits only when the queue is full.
    pub async fn send(&self, frame: Vec<u8>) -> Result<(), LinkError> {
        match &self.repr {
            Repr::Iroh(link) => link.send(frame).await,
            Repr::Memory(link) => link.send(frame).await,
        }
    }

    /// The payload of the next frame, without its length prefix. The size limit follows the
    /// reader's role: the host reads frames of at most `MAX_FRAME_GUEST` bytes, the guest
    /// frames of at most `MAX_FRAME_HOST`. A frame that breaks the framing rules closes the
    /// link with `close::VIOLATION` and gives `LinkError::Frame`.
    pub async fn recv(&self) -> Result<Vec<u8>, LinkError> {
        match &self.repr {
            Repr::Iroh(link) => link.recv().await,
            Repr::Memory(link) => link.recv().await,
        }
    }

    /// Sends one datagram of at most `MAX_DATAGRAM` bytes. It may be lost, and may overtake
    /// another.
    pub fn send_datagram(&self, bytes: &[u8]) -> Result<(), LinkError> {
        match &self.repr {
            Repr::Iroh(link) => link.send_datagram(bytes),
            Repr::Memory(link) => link.send_datagram(bytes),
        }
    }

    /// The next datagram that arrives.
    pub async fn recv_datagram(&self) -> Result<Vec<u8>, LinkError> {
        match &self.repr {
            Repr::Iroh(link) => link.recv_datagram().await,
            Repr::Memory(link) => link.recv_datagram().await,
        }
    }

    /// The kind and the round-trip time of the path in use, read from the connection now.
    pub fn path(&self) -> PathReport {
        match &self.repr {
            Repr::Iroh(link) => link.path(),
            Repr::Memory(link) => link.path(),
        }
    }

    /// The path report as it changes. Round-trip updates arrive about once a second.
    pub fn watch_path(&self) -> watch::Receiver<PathReport> {
        match &self.repr {
            Repr::Iroh(link) => link.watch_path(),
            Repr::Memory(link) => link.watch_path(),
        }
    }

    /// Closes the link with a code from `orca_protocol::close`. Frames sent before are
    /// delivered first. Does nothing if the link is already closed.
    pub fn close(&self, code: u32) {
        match &self.repr {
            Repr::Iroh(link) => link.close(code),
            Repr::Memory(link) => link.close(code),
        }
    }

    /// Resolves when the link is over, and says how: the other side closed it (with its code),
    /// this side did, or it was lost because nothing arrived for the idle timeout.
    pub async fn closed(&self) -> Closed {
        match &self.repr {
            Repr::Iroh(link) => link.closed().await,
            Repr::Memory(link) => link.closed().await,
        }
    }

    /// Resolves when nothing more travels on this link: a close asked for here has gone out
    /// behind the frames sent before it, or the link ended some other way. A side that closes a
    /// link and then shuts its endpoint down waits for this in between, so the last frames are
    /// not cut off.
    pub async fn delivered(&self) {
        match &self.repr {
            Repr::Iroh(link) => link.delivered().await,
            Repr::Memory(link) => link.delivered().await,
        }
    }
}
