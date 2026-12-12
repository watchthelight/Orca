// <wtl> project: orca | file: crates/transport/src/memory.rs | author: watchthelight </wtl>
//! A link in memory, for tests of everything above the transport.
//!
//! It is the same `Link` type as the real one. Delay, jitter, datagram loss, datagram reordering
//! and outages are scripted per direction, and time is `tokio::time`, so a test that pauses the
//! clock runs ten minutes of a Pod in milliseconds and gets the same result every time.
//!
//! What it mimics of the real link:
//!
//! - Frames arrive in the order they were sent, after the delay. They are never lost while the
//!   link is up. A frame sent during an outage waits.
//! - Datagrams may be lost, and may overtake each other.
//! - An outage stops everything. Frames wait, datagrams are lost. When it has lasted as long as
//!   the idle timeout the link is lost on both ends, as the real one is, and everything that
//!   waited is gone.
//! - A close reaches the other end after the delay, behind the frames sent before it.
//! - Dropping the last handle of an end closes with `close::NORMAL`.
//!
//! Which end is which: `memory_pair` returns the host end first and the guest end second. The
//! path report of both ends comes from the conditions: a round trip of the two delays, and the
//! kind of path the conditions name.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};

use orca_protocol::close;
use tokio::{
    sync::{Notify, watch},
    time::{Instant, sleep_until},
};

use crate::{
    IDLE_TIMEOUT, MAX_DATAGRAM,
    error::{Closed, LinkError},
    iroh_link::{Role, check_outgoing, lock},
    link::{Link, Repr},
    path::{PathKind, PathReport},
};

/// What one direction of the link does to what goes through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Direction {
    /// The least time anything takes.
    pub delay: Duration,
    /// Up to this much more, drawn uniformly for every frame and datagram. Frames still arrive
    /// in order: one that would overtake an earlier frame arrives right behind it.
    pub jitter: Duration,
    /// The chance, from 0.0 to 1.0, that a datagram is lost.
    pub loss: f64,
    /// The chance that a datagram is held back by `reorder_extra`, so that later ones overtake it.
    pub reorder: f64,
    /// How long a reordered datagram is held back.
    pub reorder_extra: Duration,
}

impl Default for Direction {
    fn default() -> Self {
        Self {
            delay: Duration::ZERO,
            jitter: Duration::ZERO,
            loss: 0.0,
            reorder: 0.0,
            reorder_extra: Duration::from_millis(50),
        }
    }
}

impl Direction {
    /// A direction with this delay and nothing else.
    pub fn with_delay(delay: Duration) -> Self {
        Self { delay, ..Self::default() }
    }
}

/// The conditions of a memory link.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditions {
    /// From the host end to the guest end.
    pub host_to_guest: Direction,
    /// From the guest end to the host end.
    pub guest_to_host: Direction,
    /// Seed of the random numbers that decide loss, reordering and jitter. The same seed and the
    /// same sequence of calls give the same result.
    pub seed: u64,
    /// The kind of path the path report shows.
    pub kind: PathKind,
}

impl Default for Conditions {
    fn default() -> Self {
        Self {
            host_to_guest: Direction::default(),
            guest_to_host: Direction::default(),
            seed: 1,
            kind: PathKind::Direct,
        }
    }
}

impl Conditions {
    /// The same delay both ways and nothing else.
    pub fn symmetric(delay: Duration) -> Self {
        Self {
            host_to_guest: Direction::with_delay(delay),
            guest_to_host: Direction::with_delay(delay),
            ..Self::default()
        }
    }
}

/// Two ends of a link in memory, with delay, jitter, loss and outages per direction.
///
/// The first link is the host end, the second the guest end. Must be called inside a Tokio
/// runtime: a small task keeps the path report current.
pub fn memory_pair(conditions: Conditions) -> (Link, Link, MemoryControl) {
    let shared = Arc::new(Shared::new(conditions));
    let host = Link { repr: Repr::Memory(MemoryEnd::new(&shared, Side::Host)) };
    let guest = Link { repr: Repr::Memory(MemoryEnd::new(&shared, Side::Guest)) };
    let watcher = Arc::clone(&shared);
    tokio::spawn(async move {
        watcher.wait_until_over().await;
        watcher.refresh_path();
    });
    (host, guest, MemoryControl { shared })
}

/// Changes what happens to a memory link while it runs.
#[derive(Clone, Debug)]
pub struct MemoryControl {
    shared: Arc<Shared>,
}

impl MemoryControl {
    /// New conditions for everything sent from now on. Items already in flight keep their times.
    /// The seed is taken over only when it differs from the current one.
    pub fn set_conditions(&self, conditions: Conditions) {
        let mut state = lock(&self.shared.state);
        if conditions.seed != state.conditions.seed {
            state.rng = Rng(conditions.seed);
        }
        state.conditions = conditions;
        state.dirty = true;
        drop(state);
        self.shared.changed();
    }

    /// The link goes silent: frames wait, datagrams are lost. If it lasts as long as the idle
    /// timeout, the link is lost.
    pub fn start_outage(&self) {
        let now = Instant::now();
        let mut state = lock(&self.shared.state);
        state.settle(now);
        if state.outage_since.is_none() && !state.lost {
            state.outage_since = Some(now);
            // What is on the wire at this moment never arrives.
            for pipe in &mut state.pipes {
                pipe.datagrams.retain(|Reverse((at, _, _))| *at <= now);
            }
            state.dirty = true;
        }
        drop(state);
        self.shared.changed();
    }

    /// The link works again, if it was not lost meanwhile. What waited is delivered.
    pub fn end_outage(&self) {
        let now = Instant::now();
        let mut state = lock(&self.shared.state);
        state.settle(now);
        if state.outage_since.take().is_some() {
            state.dirty = true;
        }
        drop(state);
        self.shared.changed();
    }

    /// Whether an outage is on.
    pub fn in_outage(&self) -> bool {
        lock(&self.shared.state).outage_since.is_some()
    }

    /// Whether the link was lost.
    pub fn is_lost(&self) -> bool {
        let mut state = lock(&self.shared.state);
        state.settle(Instant::now());
        state.lost
    }

    /// The link is lost now, on both ends, as if the path vanished and the idle timeout ran out.
    pub fn lose(&self) {
        let mut state = lock(&self.shared.state);
        state.make_lost();
        drop(state);
        self.shared.changed();
    }

    /// The host end closes with this code, as `Link::close` on that end would.
    pub fn close_host(&self, code: u32) {
        self.shared.close(Side::Host, code);
    }

    /// The guest end closes with this code.
    pub fn close_guest(&self, code: u32) {
        self.shared.close(Side::Guest, code);
    }
}

// ---------------------------------------------------------------------------------------------
// The ends
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Host,
    Guest,
}

impl Side {
    const fn index(self) -> usize {
        match self {
            Self::Host => 0,
            Self::Guest => 1,
        }
    }

    const fn other(self) -> Self {
        match self {
            Self::Host => Self::Guest,
            Self::Guest => Self::Host,
        }
    }

    const fn role(self) -> Role {
        match self {
            Self::Host => Role::Host,
            Self::Guest => Role::Guest,
        }
    }
}

/// One end of a memory link. Clones share the end; the last one dropped closes it.
#[derive(Clone)]
pub(crate) struct MemoryEnd {
    inner: Arc<EndInner>,
}

struct EndInner {
    shared: Arc<Shared>,
    side: Side,
}

impl Drop for EndInner {
    fn drop(&mut self) {
        self.shared.close(self.side, close::NORMAL);
    }
}

impl MemoryEnd {
    fn new(shared: &Arc<Shared>, side: Side) -> Self {
        Self { inner: Arc::new(EndInner { shared: Arc::clone(shared), side }) }
    }

    fn shared(&self) -> &Shared {
        &self.inner.shared
    }

    fn side(&self) -> Side {
        self.inner.side
    }

    pub(crate) fn remote_key(&self) -> [u8; 32] {
        // Stable and different per end, so tests can tell the ends apart.
        [self.side().other().index() as u8 + 1; 32]
    }

    pub(crate) async fn send(&self, frame: Vec<u8>) -> Result<(), LinkError> {
        check_outgoing(&frame, self.side().role().send_limit())?;
        let side = self.side();
        let now = Instant::now();
        let result = {
            let mut state = lock(&self.shared().state);
            state.settle(now);
            state.send_frame(side, frame, now)
        };
        self.shared().changed();
        result
    }

    pub(crate) async fn recv(&self) -> Result<Vec<u8>, LinkError> {
        let side = self.side();
        self.shared().wait(|state, now| state.recv_frame(side, now)).await
    }

    pub(crate) fn send_datagram(&self, bytes: &[u8]) -> Result<(), LinkError> {
        if bytes.len() > MAX_DATAGRAM {
            return Err(LinkError::DatagramTooLarge { len: bytes.len(), max: MAX_DATAGRAM });
        }
        let side = self.side();
        let now = Instant::now();
        let result = {
            let mut state = lock(&self.shared().state);
            state.settle(now);
            state.send_datagram(side, bytes, now)
        };
        self.shared().changed();
        result
    }

    pub(crate) async fn recv_datagram(&self) -> Result<Vec<u8>, LinkError> {
        let side = self.side();
        self.shared().wait(|state, now| state.recv_datagram(side, now)).await
    }

    pub(crate) fn path(&self) -> PathReport {
        let mut state = lock(&self.shared().state);
        state.settle(Instant::now());
        state.path_report()
    }

    pub(crate) fn watch_path(&self) -> watch::Receiver<PathReport> {
        self.shared().path.subscribe()
    }

    pub(crate) fn close(&self, code: u32) {
        self.shared().close(self.side(), code);
    }

    pub(crate) async fn closed(&self) -> Closed {
        let side = self.side();
        self.shared().wait(|state, now| state.closed(side, now)).await
    }

    pub(crate) async fn delivered(&self) {
        let side = self.side();
        self.shared().wait(|state, now| state.delivered(side, now)).await;
    }
}

// ---------------------------------------------------------------------------------------------
// Shared state
// ---------------------------------------------------------------------------------------------

struct Shared {
    state: Mutex<State>,
    wake: Notify,
    path: watch::Sender<PathReport>,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MemoryLink")
    }
}

enum Step<T> {
    Ready(T),
    /// Not yet. Look again at this time, or when something changes, whichever comes first.
    Wait(Option<Instant>),
}

/// Frames and datagrams travelling in one direction.
struct Pipe {
    frames: VecDeque<(Instant, Vec<u8>)>,
    datagrams: BinaryHeap<Reverse<(Instant, u64, Vec<u8>)>>,
    /// When the last frame, or the close, arrives. Later frames arrive at or after it.
    last_ready: Option<Instant>,
    /// The sender's close, with the time it arrives.
    close: Option<(Instant, u32)>,
    next_seq: u64,
}

impl Pipe {
    const fn new() -> Self {
        Self {
            frames: VecDeque::new(),
            datagrams: BinaryHeap::new(),
            last_ready: None,
            close: None,
            next_seq: 0,
        }
    }
}

struct State {
    conditions: Conditions,
    rng: Rng,
    outage_since: Option<Instant>,
    lost: bool,
    /// Index 0 carries host to guest, index 1 guest to host.
    pipes: [Pipe; 2],
    local_close: [Option<u32>; 2],
    /// Set when something changed that a waiter may care about.
    dirty: bool,
}

impl Shared {
    fn new(conditions: Conditions) -> Self {
        let state = State {
            conditions,
            rng: Rng(conditions.seed),
            outage_since: None,
            lost: false,
            pipes: [Pipe::new(), Pipe::new()],
            local_close: [None, None],
            dirty: false,
        };
        let (path, _) = watch::channel(PathReport {
            kind: conditions.kind,
            rtt: Some(conditions.host_to_guest.delay + conditions.guest_to_host.delay),
        });
        Self { state: Mutex::new(state), wake: Notify::new(), path }
    }

    fn changed(&self) {
        self.wake.notify_waiters();
        self.refresh_path();
    }

    fn refresh_path(&self) {
        let mut state = lock(&self.state);
        state.settle(Instant::now());
        let report = state.path_report();
        drop(state);
        self.path.send_if_modified(|current| {
            if *current == report {
                false
            } else {
                *current = report;
                true
            }
        });
    }

    fn close(&self, side: Side, code: u32) {
        let now = Instant::now();
        let mut state = lock(&self.state);
        state.settle(now);
        state.close(side, code, now);
        drop(state);
        self.changed();
    }

    /// Runs `step` until it is ready, sleeping until the time it names or until anything changes.
    async fn wait<T>(&self, mut step: impl FnMut(&mut State, Instant) -> Step<T>) -> T {
        loop {
            let notified = self.wake.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            let now = Instant::now();
            let (outcome, dirty) = {
                let mut state = lock(&self.state);
                state.settle(now);
                let outcome = step(&mut state, now);
                (outcome, std::mem::take(&mut state.dirty))
            };
            if dirty {
                self.wake.notify_waiters();
                self.refresh_path();
            }
            match outcome {
                Step::Ready(value) => return value,
                Step::Wait(Some(at)) => {
                    tokio::select! {
                        () = &mut notified => {}
                        () = sleep_until(at) => {}
                    }
                }
                Step::Wait(None) => notified.await,
            }
        }
    }

    /// Returns when the link is lost or either end has closed and the other end learned of it.
    async fn wait_until_over(&self) {
        self.wait(|state, now| {
            if state.lost || state.local_close.iter().any(Option::is_some) {
                // A closed link needs no more path updates once the close has arrived too.
                let arrived = state.pipes.iter().all(|p| p.close.is_none_or(|(at, _)| at <= now));
                if state.lost || arrived {
                    return Step::Ready(());
                }
                let next = state.pipes.iter().filter_map(|p| p.close.map(|(at, _)| at)).max();
                return Step::Wait(next);
            }
            Step::Wait(None)
        })
        .await;
    }
}

impl State {
    fn lost_at(&self) -> Option<Instant> {
        self.outage_since.map(|since| since + IDLE_TIMEOUT)
    }

    /// Applies what the passing of time does: an outage that lasted long enough loses the link.
    fn settle(&mut self, now: Instant) {
        if !self.lost && self.lost_at().is_some_and(|at| now >= at) {
            self.make_lost();
        }
    }

    fn make_lost(&mut self) {
        if !self.lost {
            self.lost = true;
            self.outage_since = None;
            for pipe in &mut self.pipes {
                pipe.frames.clear();
                pipe.datagrams.clear();
            }
            self.dirty = true;
        }
    }

    fn direction(&self, from: Side) -> Direction {
        match from {
            Side::Host => self.conditions.host_to_guest,
            Side::Guest => self.conditions.guest_to_host,
        }
    }

    fn path_report(&self) -> PathReport {
        let over = self.lost || self.local_close.iter().any(Option::is_some);
        if over {
            PathReport::unavailable()
        } else {
            PathReport {
                kind: self.conditions.kind,
                rtt: Some(
                    self.conditions.host_to_guest.delay + self.conditions.guest_to_host.delay,
                ),
            }
        }
    }

    /// When the other end learned that `from` closed, if it did.
    fn peer_close(&self, from: Side) -> Option<(Instant, u32)> {
        self.pipes[from.index()].close
    }

    fn peer_close_due(&self, from: Side, now: Instant) -> Option<u32> {
        if self.outage_since.is_some() {
            return None;
        }
        self.peer_close(from).filter(|(at, _)| *at <= now).map(|(_, code)| code)
    }

    fn send_frame(&mut self, side: Side, frame: Vec<u8>, now: Instant) -> Result<(), LinkError> {
        if let Some(code) = self.local_close[side.index()] {
            return Err(LinkError::Closed(Closed::Local(code)));
        }
        if self.lost {
            return Err(LinkError::Closed(Closed::Lost));
        }
        if let Some(code) = self.peer_close_due(side.other(), now) {
            return Err(LinkError::Closed(Closed::Peer(code)));
        }
        let direction = self.direction(side);
        let jitter = self.rng.up_to(direction.jitter);
        let pipe = &mut self.pipes[side.index()];
        let mut ready = now + direction.delay + jitter;
        if let Some(last) = pipe.last_ready {
            ready = ready.max(last);
        }
        pipe.last_ready = Some(ready);
        // The payload only: the length prefix has been checked and is of no use in memory.
        pipe.frames.push_back((ready, frame[orca_protocol::frame::HEADER_LEN..].to_vec()));
        self.dirty = true;
        Ok(())
    }

    fn recv_frame(&mut self, side: Side, now: Instant) -> Step<Result<Vec<u8>, LinkError>> {
        if let Some(code) = self.local_close[side.index()] {
            return Step::Ready(Err(LinkError::Closed(Closed::Local(code))));
        }
        if self.lost {
            return Step::Ready(Err(LinkError::Closed(Closed::Lost)));
        }
        let from = side.other();
        if self.outage_since.is_some() {
            return Step::Wait(self.lost_at());
        }
        let pipe = &mut self.pipes[from.index()];
        if pipe.frames.front().is_some_and(|(at, _)| *at <= now)
            && let Some((_, payload)) = pipe.frames.pop_front()
        {
            self.dirty = true;
            return Step::Ready(Ok(payload));
        }
        let next_frame = pipe.frames.front().map(|(at, _)| *at);
        if let Some((at, code)) = pipe.close {
            if at <= now {
                return Step::Ready(Err(LinkError::Closed(Closed::Peer(code))));
            }
            return Step::Wait(Some(next_frame.map_or(at, |f| f.min(at))));
        }
        Step::Wait(next_frame)
    }

    fn send_datagram(&mut self, side: Side, bytes: &[u8], now: Instant) -> Result<(), LinkError> {
        if let Some(code) = self.local_close[side.index()] {
            return Err(LinkError::Closed(Closed::Local(code)));
        }
        if self.lost {
            return Err(LinkError::Closed(Closed::Lost));
        }
        if let Some(code) = self.peer_close_due(side.other(), now) {
            return Err(LinkError::Closed(Closed::Peer(code)));
        }
        let direction = self.direction(side);
        // The numbers are drawn whether or not they are needed, so that an outage does not
        // change what the rest of a seeded run does.
        let lose = self.rng.unit() < direction.loss;
        let hold = self.rng.unit() < direction.reorder;
        let jitter = self.rng.up_to(direction.jitter);
        if lose || self.outage_since.is_some() {
            return Ok(());
        }
        let mut ready = now + direction.delay + jitter;
        if hold {
            ready += direction.reorder_extra;
        }
        let pipe = &mut self.pipes[side.index()];
        let seq = pipe.next_seq;
        pipe.next_seq += 1;
        pipe.datagrams.push(Reverse((ready, seq, bytes.to_vec())));
        self.dirty = true;
        Ok(())
    }

    fn recv_datagram(&mut self, side: Side, now: Instant) -> Step<Result<Vec<u8>, LinkError>> {
        if let Some(code) = self.local_close[side.index()] {
            return Step::Ready(Err(LinkError::Closed(Closed::Local(code))));
        }
        if self.lost {
            return Step::Ready(Err(LinkError::Closed(Closed::Lost)));
        }
        let from = side.other();
        if self.outage_since.is_some() {
            return Step::Wait(self.lost_at());
        }
        let pipe = &mut self.pipes[from.index()];
        if pipe.datagrams.peek().is_some_and(|Reverse((at, _, _))| *at <= now)
            && let Some(Reverse((_, _, bytes))) = pipe.datagrams.pop()
        {
            self.dirty = true;
            return Step::Ready(Ok(bytes));
        }
        let next = pipe.datagrams.peek().map(|Reverse((at, _, _))| *at);
        if let Some((at, code)) = pipe.close {
            if at <= now {
                return Step::Ready(Err(LinkError::Closed(Closed::Peer(code))));
            }
            return Step::Wait(Some(next.map_or(at, |n| n.min(at))));
        }
        Step::Wait(next)
    }

    fn close(&mut self, side: Side, code: u32, now: Instant) {
        if self.lost || self.local_close[side.index()].is_some() {
            return;
        }
        self.local_close[side.index()] = Some(code);
        let direction = self.direction(side);
        let jitter = self.rng.up_to(direction.jitter);
        let pipe = &mut self.pipes[side.index()];
        let mut ready = now + direction.delay + jitter;
        if let Some(last) = pipe.last_ready {
            ready = ready.max(last);
        }
        pipe.last_ready = Some(ready);
        pipe.close = Some((ready, code));
        self.dirty = true;
    }

    /// Ready once this side's close has arrived at the other end, or the link is over for
    /// another reason.
    fn delivered(&self, side: Side, now: Instant) -> Step<()> {
        if self.lost {
            return Step::Ready(());
        }
        if self.outage_since.is_some() {
            return Step::Wait(self.lost_at());
        }
        if let Some((at, _)) = self.pipes[side.index()].close {
            return if at <= now { Step::Ready(()) } else { Step::Wait(Some(at)) };
        }
        if self.peer_close_due(side.other(), now).is_some() {
            return Step::Ready(());
        }
        Step::Wait(self.peer_close(side.other()).map(|(at, _)| at))
    }

    fn closed(&self, side: Side, now: Instant) -> Step<Closed> {
        if let Some(code) = self.local_close[side.index()] {
            return Step::Ready(Closed::Local(code));
        }
        if self.lost {
            return Step::Ready(Closed::Lost);
        }
        if let Some(code) = self.peer_close_due(side.other(), now) {
            return Step::Ready(Closed::Peer(code));
        }
        let arrives = self.peer_close(side.other()).map(|(at, _)| at);
        let wake = match (arrives, self.lost_at()) {
            (Some(a), Some(l)) => Some(a.min(l)),
            (a, l) => a.or(l),
        };
        Step::Wait(wake)
    }
}

/// SplitMix64: small, fast, and the same on every platform.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in [0, max).
    fn up_to(&mut self, max: Duration) -> Duration {
        max.mul_f64(self.unit())
    }
}
