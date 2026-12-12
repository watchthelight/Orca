// <wtl> project: orca | file: crates/engine/src/wire.rs | author: watchthelight </wtl>
//! A link as an engine holds it.
//!
//! The engine's loop must never wait for the other side. A [`Line`] therefore puts a writer task
//! with a bounded queue in front of the link, and reader tasks behind it that turn what arrives
//! into [`Wire`] events on a bounded channel: a peer that floods is slowed down by the link's own
//! flow control, and a peer that stops reading fills the queue and loses the connection.
//!
//! Frames are read by `Link::recv` alone. It gives every frame that arrived before a close and
//! then the close, so a last `ended` or `refused` is never lost behind it.

use orca_protocol::{Validate, clock::ClockPacket, close, frame};
use orca_transport::{Closed, Link, LinkError};
use serde::de::DeserializeOwned;
use tokio::{sync::mpsc, task::JoinHandle};

use crate::{clock::Clock, pace::Bucket};

/// Frames that may wait for the link before the other side counts as not reading.
const WRITE_QUEUE: usize = 1024;
/// Clock pings the host answers in a second at most. A guest sends one a second at its fastest
/// setting four, and a handful in quick succession after a start or a reset.
const PINGS_PER_SECOND: u32 = 20;
/// Clock pings the host answers in one go.
const PING_BURST: u32 = 20;

/// Something that arrived on a link, or happened to it. `line` says which link.
#[derive(Debug)]
pub(crate) enum Wire<M> {
    /// A message.
    Message {
        /// The link.
        line: u64,
        /// The message.
        message: M,
    },
    /// A frame that does not read as a message of this protocol.
    Garbage {
        /// The link.
        line: u64,
    },
    /// A datagram, and what the engine's clock read when it arrived.
    Datagram {
        /// The link.
        line: u64,
        /// The bytes.
        bytes: Vec<u8>,
        /// The arrival time.
        at: u64,
    },
    /// The link is over.
    Closed {
        /// The link.
        line: u64,
        /// How it ended.
        how: Closed,
    },
}

#[derive(Debug)]
enum Out {
    Frame(Vec<u8>),
    Close(u32),
}

/// A link with its writer and readers.
#[derive(Debug)]
pub(crate) struct Line {
    id: u64,
    link: Link,
    out: mpsc::Sender<Out>,
    writer: JoinHandle<()>,
    readers: Vec<JoinHandle<()>>,
}

impl Line {
    /// Puts a writer in front of `link`. Nothing is read until a reader is started.
    pub(crate) fn open(id: u64, link: Link) -> Self {
        let (out, queue) = mpsc::channel(WRITE_QUEUE);
        let writer = tokio::spawn(write(link.clone(), queue));
        Self { id, link, out, writer, readers: Vec::new() }
    }

    /// The number that events of this link carry.
    pub(crate) const fn id(&self) -> u64 {
        self.id
    }

    /// The link itself, for datagrams and the path report.
    pub(crate) const fn link(&self) -> &Link {
        &self.link
    }

    /// Starts reading frames as messages of type `M`.
    pub(crate) fn read<M>(&mut self, to: mpsc::Sender<Wire<M>>)
    where
        M: DeserializeOwned + Validate + Send + 'static,
    {
        self.readers.push(tokio::spawn(read(self.id, self.link.clone(), to)));
    }

    /// Host: answers the guest's clock pings from here on, without going through the engine's
    /// loop, so that the two times in an answer are as close to the wire as they can be.
    pub(crate) fn answer_pings(&mut self, clock: Clock) {
        self.readers.push(tokio::spawn(answer_pings(self.link.clone(), clock)));
    }

    /// Guest: hands datagrams on with the time they arrived.
    pub(crate) fn read_datagrams<M: Send + 'static>(
        &mut self,
        clock: Clock,
        to: mpsc::Sender<Wire<M>>,
    ) {
        self.readers.push(tokio::spawn(read_datagrams(self.id, self.link.clone(), clock, to)));
    }

    /// Queues a frame as `orca_protocol::frame::encode` made it. `false` when the queue is full,
    /// which means the other side has stopped reading, or when the link is over.
    pub(crate) fn send(&self, frame: Vec<u8>) -> bool {
        self.out.try_send(Out::Frame(frame)).is_ok()
    }

    /// Stops reading and closes the link behind what was queued.
    pub(crate) fn close(self, code: u32) -> Farewell {
        for reader in &self.readers {
            reader.abort();
        }
        if self.out.try_send(Out::Close(code)).is_err() {
            // The queue is full or the writer has ended: nothing more goes out in order.
            self.link.close(code);
        }
        Farewell { writer: self.writer, link: self.link }
    }
}

/// A link that is being closed. The last frames may still be on their way.
#[derive(Debug)]
pub(crate) struct Farewell {
    writer: JoinHandle<()>,
    link: Link,
}

impl Farewell {
    /// Waits until what was queued has gone out and the close behind it has arrived, or the
    /// link is over some other way. An endpoint that is shut down before this cuts the last
    /// frames off.
    pub(crate) async fn delivered(self) {
        let _ = self.writer.await;
        self.link.delivered().await;
    }
}

async fn write(link: Link, mut queue: mpsc::Receiver<Out>) {
    loop {
        match queue.recv().await {
            Some(Out::Frame(frame)) => match link.send(frame).await {
                // A frame the link does not take is left out. The engine made it with the
                // limit of this direction, so this does not happen.
                Ok(()) | Err(LinkError::BadFrame(_)) => {}
                // The link is over. The reader tells the engine.
                Err(_) => return,
            },
            Some(Out::Close(code)) => {
                link.close(code);
                return;
            }
            None => {
                // The line was dropped without a close.
                link.close(close::NORMAL);
                return;
            }
        }
    }
}

async fn read<M>(line: u64, link: Link, to: mpsc::Sender<Wire<M>>)
where
    M: DeserializeOwned + Validate + Send + 'static,
{
    loop {
        let event = match link.recv().await {
            Ok(payload) => match frame::decode::<M>(&payload) {
                Ok(message) => Wire::Message { line, message },
                Err(_) => Wire::Garbage { line },
            },
            Err(LinkError::Closed(how)) => Wire::Closed { line, how },
            // The transport has closed the link already.
            Err(LinkError::Frame(_)) => Wire::Garbage { line },
            Err(_) => Wire::Closed { line, how: Closed::Lost },
        };
        let last = matches!(event, Wire::Garbage { .. } | Wire::Closed { .. });
        if to.send(event).await.is_err() || last {
            return;
        }
    }
}

async fn answer_pings(link: Link, clock: Clock) {
    let mut budget = Bucket::new(PINGS_PER_SECOND, PING_BURST);
    loop {
        let Ok(bytes) = link.recv_datagram().await else { return };
        let received = clock.micros();
        let Ok(ClockPacket::Ping(ping)) = ClockPacket::decode(&bytes) else { continue };
        if !budget.take(received) {
            continue;
        }
        let pong = ping.answer(received, clock.micros());
        let _ = link.send_datagram(&pong.encode());
    }
}

async fn read_datagrams<M: Send + 'static>(
    line: u64,
    link: Link,
    clock: Clock,
    to: mpsc::Sender<Wire<M>>,
) {
    loop {
        let Ok(bytes) = link.recv_datagram().await else { return };
        let at = clock.micros();
        if to.send(Wire::Datagram { line, bytes, at }).await.is_err() {
            return;
        }
    }
}
