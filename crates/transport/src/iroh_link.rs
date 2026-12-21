// <wtl> project: orca | file: crates/transport/src/iroh_link.rs | author: watchthelight </wtl>
//! The link over an iroh connection: one control stream, datagrams, path information.
//!
//! Three small tasks serve one link. The reader pulls bytes off the stream as they arrive, cuts
//! them into frames and queues the frames, so nothing waits in the QUIC layer when the other side
//! closes. The writer sends whole frames in the order they were handed in, and on close it flushes
//! first. The path watcher keeps the path report current.

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use bytes::Bytes;
use iroh::{
    TransportAddr,
    endpoint::{Connection, ConnectionError, RecvStream, SendDatagramError, SendStream},
};
use n0_future::StreamExt;
use orca_protocol::{
    close,
    frame::{FrameReader, HEADER_LEN, MAX_FRAME_GUEST, MAX_FRAME_HOST},
};
use tokio::{
    sync::{Mutex as AsyncMutex, mpsc, watch},
    time::{sleep, timeout},
};

use crate::{
    MAX_DATAGRAM,
    error::{Closed, LinkError},
    net::Routes,
    path::{PathKind, PathReport, classify_ip},
};

/// Which end of the Pod this link is. It fixes the frame limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Host,
    Guest,
}

impl Role {
    /// The largest frame this end may write.
    pub(crate) const fn send_limit(self) -> usize {
        match self {
            Self::Host => MAX_FRAME_HOST,
            Self::Guest => MAX_FRAME_GUEST,
        }
    }

    /// The largest frame this end accepts.
    pub(crate) const fn recv_limit(self) -> usize {
        match self {
            Self::Host => MAX_FRAME_GUEST,
            Self::Guest => MAX_FRAME_HOST,
        }
    }
}

/// How many frames may wait in either direction before the sender or the reader is slowed down.
const QUEUE_FRAMES: usize = 16;
/// How long a closing link waits for the peer to acknowledge what it sent.
const FLUSH_WAIT: Duration = Duration::from_secs(2);
/// How long the reader waits for a close after the peer finished its stream.
const EOF_GRACE: Duration = Duration::from_millis(500);
/// How often the path report is refreshed when no path event came.
const PATH_POLL: Duration = Duration::from_secs(1);

type Received = Result<Vec<u8>, LinkError>;

/// One recently selected, authenticated UDP path. Never stored on disk or
/// transferred to a new host. A stale UDP mapping must not delay relay use.
#[derive(Clone, Default)]
pub(crate) struct LastDirect(Arc<Mutex<Option<DirectPath>>>);

struct DirectPath {
    peer: [u8; 32],
    addr: SocketAddr,
    at: tokio::time::Instant,
}

impl LastDirect {
    pub(crate) fn recent(&self, peer: [u8; 32]) -> Option<SocketAddr> {
        lock(&self.0)
            .as_ref()
            .filter(|p| p.peer == peer && p.at.elapsed() < Duration::from_secs(120))
            .map(|p| p.addr)
    }
}

pub(crate) struct IrohLink {
    conn: Connection,
    remote: [u8; 32],
    role: Role,
    outgoing: mpsc::Sender<Vec<u8>>,
    incoming: AsyncMutex<mpsc::Receiver<Received>>,
    /// The code of our own close, once it was asked for.
    close_request: watch::Sender<Option<u32>>,
    path: watch::Sender<PathReport>,
}

impl IrohLink {
    /// Starts the tasks of a link. `reader` may already hold bytes that arrived after the first
    /// frame, and carries the limit of the role.
    pub(crate) fn start(
        conn: Connection,
        remote: [u8; 32],
        role: Role,
        send: SendStream,
        recv: RecvStream,
        mut reader: FrameReader,
        guest: Option<(Option<LastDirect>, Routes)>,
    ) -> Arc<Self> {
        reader.set_limit(role.recv_limit());
        let (out_tx, out_rx) = mpsc::channel(QUEUE_FRAMES);
        let (in_tx, in_rx) = mpsc::channel(QUEUE_FRAMES);
        let (close_tx, close_rx) = watch::channel(None);
        let (path_tx, _) = watch::channel(report(&conn));

        tokio::spawn(write_loop(send, out_rx, close_rx, conn.clone()));
        tokio::spawn(read_loop(recv, reader, in_tx, conn.clone()));
        tokio::spawn(watch_paths(conn.clone(), path_tx.clone(), guest));

        Arc::new(Self {
            conn,
            remote,
            role,
            outgoing: out_tx,
            incoming: AsyncMutex::new(in_rx),
            close_request: close_tx,
            path: path_tx,
        })
    }

    pub(crate) const fn remote_key(&self) -> [u8; 32] {
        self.remote
    }

    fn local_close(&self) -> Option<u32> {
        *self.close_request.borrow()
    }

    pub(crate) async fn send(&self, frame: Vec<u8>) -> Result<(), LinkError> {
        if let Some(code) = self.local_close() {
            return Err(LinkError::Closed(Closed::Local(code)));
        }
        check_outgoing(&frame, self.role.send_limit())?;
        match self.outgoing.reserve().await {
            Ok(permit) => {
                permit.send(frame);
                Ok(())
            }
            Err(_) => Err(LinkError::Closed(self.closed().await)),
        }
    }

    pub(crate) async fn recv(&self) -> Result<Vec<u8>, LinkError> {
        if let Some(code) = self.local_close() {
            return Err(LinkError::Closed(Closed::Local(code)));
        }
        let mut queue = self.incoming.lock().await;
        match queue.recv().await {
            Some(item) => item,
            None => Err(LinkError::Closed(self.closed().await)),
        }
    }

    pub(crate) fn send_datagram(&self, bytes: &[u8]) -> Result<(), LinkError> {
        if let Some(code) = self.local_close() {
            return Err(LinkError::Closed(Closed::Local(code)));
        }
        let max = self.conn.max_datagram_size().map_or(MAX_DATAGRAM, |m| m.min(MAX_DATAGRAM));
        if bytes.len() > max {
            return Err(LinkError::DatagramTooLarge { len: bytes.len(), max });
        }
        self.conn.send_datagram(Bytes::copy_from_slice(bytes)).map_err(|e| match e {
            SendDatagramError::UnsupportedByPeer | SendDatagramError::Disabled => {
                LinkError::DatagramsUnavailable
            }
            SendDatagramError::TooLarge => LinkError::DatagramTooLarge { len: bytes.len(), max },
            SendDatagramError::ConnectionLost(e) => {
                LinkError::Closed(map_close(&e, self.local_close()))
            }
        })
    }

    pub(crate) async fn recv_datagram(&self) -> Result<Vec<u8>, LinkError> {
        if let Some(code) = self.local_close() {
            return Err(LinkError::Closed(Closed::Local(code)));
        }
        let mut closing = self.close_request.subscribe();
        tokio::select! {
            datagram = self.conn.read_datagram() => match datagram {
                Ok(bytes) => Ok(bytes.to_vec()),
                Err(e) => Err(LinkError::Closed(map_close(&e, self.local_close()))),
            },
            _ = async { let _ = closing.wait_for(Option::is_some).await; } => {
                Err(LinkError::Closed(Closed::Local(self.local_close().unwrap_or(close::NORMAL))))
            }
        }
    }

    pub(crate) fn path(&self) -> PathReport {
        if self.local_close().is_some() { PathReport::unavailable() } else { report(&self.conn) }
    }

    pub(crate) fn watch_path(&self) -> watch::Receiver<PathReport> {
        self.path.subscribe()
    }

    pub(crate) fn close(&self, code: u32) {
        self.close_request.send_if_modified(|current| {
            if current.is_none() {
                *current = Some(code);
                true
            } else {
                false
            }
        });
        self.path.send_replace(PathReport::unavailable());
    }

    pub(crate) async fn closed(&self) -> Closed {
        let mut closing = self.close_request.subscribe();
        tokio::select! {
            error = self.conn.closed() => map_close(&error, self.local_close()),
            _ = async { let _ = closing.wait_for(Option::is_some).await; } => {
                Closed::Local(self.local_close().unwrap_or(close::NORMAL))
            }
        }
    }
}

impl IrohLink {
    /// The connection is closed, by whichever side. After a close asked for here that is the
    /// moment the writer has flushed what was queued.
    pub(crate) async fn delivered(&self) {
        let _ = self.conn.closed().await;
    }
}

impl Drop for IrohLink {
    fn drop(&mut self) {
        // The last handle is gone: say goodbye instead of leaving the peer to time out. A close
        // that was asked for already keeps its code.
        self.close(close::NORMAL);
    }
}

/// A frame as `orca_protocol::frame::encode` makes it: length prefix, then that many bytes.
pub(crate) fn check_outgoing(frame: &[u8], limit: usize) -> Result<(), LinkError> {
    let Some((header, payload)) = frame.split_first_chunk::<HEADER_LEN>() else {
        return Err(LinkError::BadFrame("shorter than the length prefix".into()));
    };
    let len = usize::try_from(u32::from_be_bytes(*header)).unwrap_or(usize::MAX);
    if len == 0 {
        return Err(LinkError::BadFrame("empty payload".into()));
    }
    if len != payload.len() {
        return Err(LinkError::BadFrame("length prefix does not match the bytes".into()));
    }
    if len > limit {
        return Err(LinkError::BadFrame(format!("{len} bytes is over the limit of {limit}")));
    }
    Ok(())
}

/// What the QUIC layer says about the end of a connection, in the terms of this crate.
pub(crate) fn map_close(error: &ConnectionError, local: Option<u32>) -> Closed {
    match error {
        ConnectionError::ApplicationClosed(close_frame) => Closed::Peer(
            u32::try_from(u64::from(close_frame.error_code)).unwrap_or(close::VIOLATION),
        ),
        ConnectionError::LocallyClosed => Closed::Local(local.unwrap_or(close::NORMAL)),
        _ => Closed::Lost,
    }
}

/// The path that carries data now, read from the connection.
pub(crate) fn report(conn: &Connection) -> PathReport {
    if conn.close_reason().is_some() {
        return PathReport::unavailable();
    }
    let paths = conn.paths();
    let Some(selected) = paths.iter().find(|p| p.is_selected()) else {
        return PathReport::unavailable();
    };
    let kind = match selected.remote_addr() {
        TransportAddr::Relay(_) => PathKind::Relayed,
        TransportAddr::Ip(addr) => classify_ip(addr.ip()),
        // No custom transport is ever configured, so this cannot be a path of ours.
        _ => return PathReport::unavailable(),
    };
    PathReport { kind, rtt: Some(selected.rtt()) }
}

async fn write_loop(
    mut send: SendStream,
    mut frames: mpsc::Receiver<Vec<u8>>,
    mut close_request: watch::Receiver<Option<u32>>,
    conn: Connection,
) {
    loop {
        tokio::select! {
            biased;
            frame = frames.recv() => match frame {
                Some(frame) => {
                    if send.write_all(&frame).await.is_err() {
                        return;
                    }
                }
                None => break,
            },
            _ = async { let _ = close_request.wait_for(Option::is_some).await; } => break,
        }
    }
    // Everything handed in before the close still goes out.
    while let Ok(frame) = frames.try_recv() {
        if send.write_all(&frame).await.is_err() {
            return;
        }
    }
    let code = (*close_request.borrow()).unwrap_or(close::NORMAL);
    if send.finish().is_ok() {
        let _ = timeout(FLUSH_WAIT, send.stopped()).await;
    }
    conn.close(code.into(), b"");
}

async fn read_loop(
    mut recv: RecvStream,
    mut reader: FrameReader,
    queue: mpsc::Sender<Received>,
    conn: Connection,
) {
    let mut buffer = vec![0u8; 16 * 1024];
    loop {
        loop {
            match reader.next_frame() {
                Ok(Some(payload)) => {
                    if queue.send(Ok(payload)).await.is_err() {
                        return;
                    }
                }
                Ok(None) => break,
                Err(error) => {
                    conn.close(close::VIOLATION.into(), b"");
                    let _ = queue.send(Err(LinkError::Frame(error.to_string()))).await;
                    return;
                }
            }
        }
        match recv.read(&mut buffer).await {
            Ok(Some(n)) => reader.extend(&buffer[..n]),
            Ok(None) => {
                // The peer finished its side of the stream. Its close should follow at once.
                if timeout(EOF_GRACE, conn.closed()).await.is_err() {
                    conn.close(close::NORMAL.into(), b"");
                }
                return;
            }
            Err(_) => return,
        }
    }
}

/// A backup is useful only when the current relay stays disconnected
/// and no packets arrive for two keep-alive intervals.
fn stalled(outage: &mut Option<(tokio::time::Instant, u64)>, received: Option<u64>) -> bool {
    let Some(count) = received else {
        *outage = None;
        return false;
    };
    let now = tokio::time::Instant::now();
    if let Some((since, previous)) = *outage
        && previous == count
    {
        return now.duration_since(since) >= crate::KEEP_ALIVE * 2;
    }
    *outage = Some((now, count));
    false
}

async fn watch_paths(
    conn: Connection,
    report_tx: watch::Sender<PathReport>,
    guest: Option<(Option<LastDirect>, Routes)>,
) {
    let mut events = conn.path_events();
    let mut events_open = true;
    let mut outage = None;
    loop {
        if let Some((direct, routes)) = &guest {
            let paths = conn.paths();
            let selected = paths.iter().find(|p| p.is_selected());
            let interrupted = match selected.as_ref().map(|p| p.remote_addr()) {
                Some(TransportAddr::Ip(addr)) => {
                    if let Some(cache) = direct {
                        *lock(&cache.0) = Some(DirectPath {
                            peer: *conn.remote_id().as_bytes(),
                            addr: *addr,
                            at: tokio::time::Instant::now(),
                        });
                    }
                    false
                }
                Some(TransportAddr::Relay(url)) => routes.has_backup_for(url),
                _ => false,
            };
            if stalled(&mut outage, interrupted.then(|| conn.stats().udp_rx.datagrams)) {
                conn.close(close::NORMAL.into(), b"");
                report_tx.send_replace(PathReport::unavailable());
                return;
            }
        }
        let wait = sleep(PATH_POLL);
        tokio::select! {
            _ = conn.closed() => {
                report_tx.send_replace(PathReport::unavailable());
                return;
            }
            event = events.next(), if events_open => {
                events_open = event.is_some();
            }
            () = wait => {}
        }
        let now = report(&conn);
        report_tx.send_if_modified(|current| {
            if *current == now {
                false
            } else {
                *current = now;
                true
            }
        });
    }
}

/// A small helper for state shared with std mutexes: a poisoned lock still holds usable data.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use orca_protocol::{GuestMessage, frame};

    #[tokio::test(start_paused = true)]
    async fn received_packets_and_recovery_restart_the_outage_timer() {
        let mut outage = None;
        assert!(!stalled(&mut outage, Some(10)));
        tokio::time::advance(crate::KEEP_ALIVE * 2).await;
        assert!(!stalled(&mut outage, Some(11)));
        tokio::time::advance(crate::KEEP_ALIVE).await;
        assert!(!stalled(&mut outage, Some(11)));
        assert!(!stalled(&mut outage, None));
        tokio::time::advance(crate::KEEP_ALIVE * 2).await;
        assert!(!stalled(&mut outage, Some(11)));
        tokio::time::advance(crate::KEEP_ALIVE * 2).await;
        assert!(stalled(&mut outage, Some(11)));
    }

    #[tokio::test(start_paused = true)]
    async fn direct_hint_is_private_to_the_host_and_expires() {
        let cache = LastDirect::default();
        let addr = "127.0.0.1:4321".parse().expect("test socket");
        *lock(&cache.0) = Some(DirectPath { peer: [1; 32], addr, at: tokio::time::Instant::now() });
        assert_eq!(cache.recent([1; 32]), Some(addr));
        assert_eq!(cache.recent([2; 32]), None);
        tokio::time::advance(Duration::from_secs(120)).await;
        assert_eq!(cache.recent([1; 32]), None);
    }

    #[test]
    fn whole_frames_pass_and_broken_ones_do_not() {
        let good = frame::encode(&GuestMessage::Leave, MAX_FRAME_GUEST).expect("encode");
        assert!(check_outgoing(&good, MAX_FRAME_GUEST).is_ok());
        assert!(check_outgoing(&good[..good.len() - 1], MAX_FRAME_GUEST).is_err());
        assert!(check_outgoing(&[0, 0, 0], MAX_FRAME_GUEST).is_err());
        assert!(check_outgoing(&[0, 0, 0, 0], MAX_FRAME_GUEST).is_err());
        let mut padded = good.clone();
        padded.push(b'x');
        assert!(check_outgoing(&padded, MAX_FRAME_GUEST).is_err());
        assert!(check_outgoing(&good, 4).is_err());
    }

    #[test]
    fn roles_read_and_write_with_opposite_limits() {
        assert_eq!(Role::Host.recv_limit(), Role::Guest.send_limit());
        assert_eq!(Role::Guest.recv_limit(), Role::Host.send_limit());
    }
}
