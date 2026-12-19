// <wtl> project: orca | file: crates/transport/src/listener.rs | author: watchthelight </wtl>
//! The host's side: the Pod endpoint, invitations, and admission of connections.
//!
//! A connection goes through these steps before the session sees it: the endpoint accepts it
//! (if the limits allow), TLS completes, the guest opens the control stream and sends its first
//! frame within five seconds, and that frame decodes as a valid `hello`. Anything else closes
//! the connection. Only then does `PodListener::accept` return it as an `Incoming`.

use std::{
    collections::HashMap,
    fmt,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use iroh::{
    Endpoint, SecretKey,
    endpoint::{Connection, Incoming as QuicIncoming, RecvStream, SendStream},
};
use orca_protocol::{
    ALPN_DOORBELL, ALPN_POD, GuestMessage, Hello, HostMessage, RefuseReason, Refused, close,
    frame::{self, FrameReader, MAX_FRAME_HOST, MAX_FRAME_UNADMITTED},
    invite::{
        Code, EXPORT_ADMISSION_PROOF, EXPORT_MATCH, Invitation, Ticket, match_number,
        random_secret, stretch,
    },
};
use tokio::{
    sync::{Mutex as AsyncMutex, Notify, mpsc, oneshot, watch},
    task::JoinHandle,
    time::{Instant, sleep_until, timeout},
};

use crate::{
    CONNECTION_WINDOW, CONNECTIONS_PER_WINDOW, FIRST_FRAME_TIMEOUT, MAX_UNADMITTED,
    config::{Config, RelayAllow},
    doorbell,
    error::TransportError,
    gate::{Denied, Gate},
    invites::{Attempt, Invites, SeatTaken},
    iroh_link::{IrohLink, Role, lock},
    link::Link,
    net::{self, Spec},
};

pub use crate::invites::{Admission, Notice};

/// How long `open_code` waits for the doorbell to reach its relay before it hands out the code.
const DOORBELL_ONLINE_WAIT: Duration = Duration::from_secs(5);
/// How long a code that was drawn ahead is kept for the first `open_code`.
const DRAWN_AHEAD_KEEP: Duration = Duration::from_secs(10 * 60);
/// How long a refusal is given to arrive before the connection is closed.
const REFUSE_FLUSH: Duration = Duration::from_secs(2);

/// A connection that is not admitted yet, as far as the gate is concerned.
struct Slot {
    conn: Option<(Connection, [u8; 32])>,
    /// Whether it still counts against the limit of unadmitted connections.
    counted: bool,
}

pub(crate) struct State {
    pub(crate) invites: Invites,
    pub(crate) gate: Gate,
    slots: HashMap<u64, Slot>,
    next_id: u64,
    doorbell: Option<doorbell::Handle>,
    closed: bool,
    last_rate_notice: Option<Instant>,
}

impl State {
    fn uncount(&mut self, id: u64) {
        if let Some(slot) = self.slots.get_mut(&id)
            && slot.counted
        {
            slot.counted = false;
            self.gate.leave();
        }
    }

    fn fresh_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

pub(crate) struct Shared {
    pub(crate) endpoint: Endpoint,
    pub(crate) allow: RelayAllow,
    pub(crate) config: Config,
    pub(crate) key: [u8; 32],
    pub(crate) state: Mutex<State>,
    shutdown: watch::Sender<bool>,
    subscribers: Mutex<Vec<mpsc::UnboundedSender<Notice>>>,
    wake: Notify,
}

impl Shared {
    pub(crate) fn emit(&self, notices: &[Notice]) {
        if notices.is_empty() {
            return;
        }
        let mut subscribers = lock(&self.subscribers);
        subscribers.retain(|tx| notices.iter().all(|notice| tx.send(*notice).is_ok()));
    }

    pub(crate) fn poke(&self) {
        self.wake.notify_one();
    }

    /// Stops a doorbell that no longer stands for the open code.
    pub(crate) fn sync_doorbell(&self, state: &mut State) {
        let current = state.invites.code_id();
        if state.doorbell.as_ref().is_some_and(|d| Some(d.id) != current)
            && let Some(mut handle) = state.doorbell.take()
        {
            handle.stop();
        }
    }

    /// The ticket bytes for a secret: this Pod's key, the secret, and the home relay if known.
    pub(crate) fn ticket(&self, secret: [u8; 16]) -> Result<Ticket, TransportError> {
        let relay = self.endpoint.addr().relay_urls().next().map(ToString::to_string);
        let mut ticket = Ticket { host: self.key, secret, relay };
        if ticket.to_bytes().is_err() {
            // A relay address that does not fit the ticket format is left out: the guest then
            // finds the host by its key.
            ticket.relay = None;
        }
        ticket.to_bytes().map_err(|e| TransportError::Invitation(e.to_string()))?;
        Ok(ticket)
    }

    /// The doorbell of code `id` was rung.
    pub(crate) fn doorbell_attempt(&self, id: u64, correct: bool, pass: [u8; 16]) -> Attempt {
        let (attempt, notice) = {
            let mut state = lock(&self.state);
            let result = state.invites.doorbell_attempt(id, correct, pass, Instant::now());
            self.sync_doorbell(&mut state);
            result
        };
        if let Some(notice) = notice {
            self.emit(&[notice]);
        }
        self.poke();
        attempt
    }

    fn check_admission(&self, exported: &[u8; 32], hello: &Hello) -> Admission {
        let (admission, notice) = {
            let mut state = lock(&self.state);
            let result = state.invites.check_admission(exported, &hello.admit, Instant::now());
            self.sync_doorbell(&mut state);
            result
        };
        if let Some(notice) = notice {
            self.emit(&[notice]);
        }
        self.poke();
        admission
    }
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Shared")
    }
}

/// The host's Pod endpoint. One per Pod, with a fresh random key.
pub struct PodListener {
    shared: Arc<Shared>,
    queue: AsyncMutex<mpsc::Receiver<Incoming>>,
    /// The first code, drawn while the Pod endpoint finds its relay.
    ahead: Mutex<Option<JoinHandle<Result<Drawn, TransportError>>>>,
}

/// A code whose doorbell endpoint is bound and, where there are relays, has had its time to
/// reach one. Nobody answers at that endpoint until the code is opened.
struct Drawn {
    code: Code,
    code_key: [u8; 32],
    bell: Endpoint,
    at: Instant,
}

/// Draws a code and brings its doorbell endpoint up.
async fn draw(shared: Arc<Shared>) -> Result<Drawn, TransportError> {
    let code = Code::random().map_err(|_| TransportError::Random)?;
    let day = orca_protocol::invite::utc_day(net::unix_now());
    // About 75 ms of CPU and 64 MiB: not on the async threads.
    let stretched = tokio::task::spawn_blocking(move || stretch(&code, day))
        .await
        .map_err(|e| TransportError::Stretch(e.to_string()))?
        .map_err(|e| TransportError::Stretch(e.to_string()))?;
    let bell = net::bind(Spec {
        config: &shared.config,
        allow: &shared.allow,
        secret: SecretKey::from_bytes(&stretched.doorbell_secret),
        alpn: Some(ALPN_DOORBELL),
        publish: true,
    })
    .await?;
    if !shared.allow.is_disabled() {
        // Give the doorbell a moment to reach its relay and publish itself.
        let _ = timeout(DOORBELL_ONLINE_WAIT, bell.online()).await;
    }
    Ok(Drawn { code, code_key: stretched.code_key, bell, at: Instant::now() })
}

impl fmt::Debug for PodListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PodListener").finish_non_exhaustive()
    }
}

impl PodListener {
    /// Binds the Pod endpoint with a fresh key and starts accepting connections.
    pub async fn bind(config: &Config) -> Result<Self, TransportError> {
        let allow = RelayAllow::for_host(&config.relays).await?;
        let endpoint = net::bind(Spec {
            config,
            allow: &allow,
            secret: SecretKey::generate(),
            alpn: Some(ALPN_POD),
            publish: true,
        })
        .await?;
        let key = net::key_bytes(&endpoint.id());
        let (queue_tx, queue_rx) = mpsc::channel(MAX_UNADMITTED + 2);
        let (shutdown, _) = watch::channel(false);
        let shared = Arc::new(Shared {
            endpoint,
            allow,
            config: config.clone(),
            key,
            state: Mutex::new(State {
                invites: Invites::default(),
                gate: Gate::new(CONNECTION_WINDOW, CONNECTIONS_PER_WINDOW, MAX_UNADMITTED),
                slots: HashMap::new(),
                next_id: 0,
                doorbell: None,
                closed: false,
                last_rate_notice: None,
            }),
            shutdown,
            subscribers: Mutex::new(Vec::new()),
            wake: Notify::new(),
        });
        tokio::spawn(accept_loop(Arc::clone(&shared), queue_tx));
        tokio::spawn(maintenance(Arc::clone(&shared)));
        // A host asks for a code as soon as the Pod stands. The doorbell needs as long to
        // reach its relay as the Pod endpoint does, so it starts now and not after it. Without
        // relays there is nothing to wait for and nothing to gain.
        let ahead = (!shared.allow.is_disabled()).then(|| tokio::spawn(draw(Arc::clone(&shared))));
        Ok(Self { shared, queue: AsyncMutex::new(queue_rx), ahead: Mutex::new(ahead) })
    }

    /// The public key of the Pod endpoint.
    pub fn key(&self) -> [u8; 32] {
        self.shared.key
    }

    /// The relay this endpoint is reached through, as an address, when it has one and the
    /// address fits an invitation. A guest who has a seat is told it together with the key
    /// when the Pod moves here (protocol minor 8).
    pub fn relay(&self) -> Option<String> {
        self.shared
            .endpoint
            .addr()
            .relay_urls()
            .next()
            .map(ToString::to_string)
            .filter(|url| url.len() <= orca_protocol::invite::MAX_RELAY_URL)
    }

    /// Waits until the endpoint can be reached from outside (its home relay is known), or the
    /// time is up. With relays disabled there is nothing to wait for.
    pub async fn ready(&self, wait: Duration) -> bool {
        if self.shared.allow.is_disabled() {
            return true;
        }
        timeout(wait, self.shared.endpoint.online()).await.is_ok()
    }

    /// Makes the invitation link, `orca://join/<ticket>`. One link secret is open at a time: a
    /// second call replaces it. It lasts until used, cancelled, or 24 hours.
    pub fn open_link(&self) -> Result<String, TransportError> {
        let secret = random_secret().map_err(|_| TransportError::Random)?;
        let ticket = self.shared.ticket(secret)?;
        let link = Invitation::Ticket(ticket)
            .link()
            .map_err(|e| TransportError::Invitation(e.to_string()))?;
        {
            let mut state = lock(&self.shared.state);
            if state.closed {
                return Err(TransportError::Closed);
            }
            state
                .invites
                .open_link(secret, Instant::now())
                .map_err(|SeatTaken| TransportError::SeatTaken)?;
        }
        self.shared.poke();
        Ok(link)
    }

    /// Draws a code and answers at its doorbell for `lifetime`. An older code stops working at
    /// once. The settings layer keeps the lifetime between 2 and 30 minutes; this method takes
    /// what it is given.
    pub async fn open_code(&self, lifetime: Duration) -> Result<Code, TransportError> {
        {
            let state = lock(&self.shared.state);
            if state.closed {
                return Err(TransportError::Closed);
            }
            if state.invites.full() {
                return Err(TransportError::SeatTaken);
            }
        }
        // The first call takes the code that was drawn when the Pod endpoint was bound.
        let ahead = lock(&self.ahead).take();
        let kept = match ahead {
            Some(task) => match task.await {
                Ok(Ok(drawn)) if drawn.at.elapsed() <= DRAWN_AHEAD_KEEP => Some(drawn),
                Ok(Ok(old)) => {
                    old.bell.close().await;
                    None
                }
                _ => None,
            },
            None => None,
        };
        let Drawn { code, code_key, bell, .. } = match kept {
            Some(drawn) => drawn,
            None => draw(Arc::clone(&self.shared)).await?,
        };
        let id = lock(&self.shared.state).fresh_id();

        let (stop_tx, stop_rx) = oneshot::channel();
        let handle = doorbell::Handle::new(
            id,
            stop_tx,
            net::key_bytes(&bell.id()),
            net::loopback_addrs(&bell),
        );
        let installed = {
            let mut state = lock(&self.shared.state);
            if state.closed {
                Err(TransportError::Closed)
            } else {
                state
                    .invites
                    .open_code(id, Instant::now() + lifetime)
                    .map_err(|SeatTaken| TransportError::SeatTaken)
                    // The previous doorbell, if any, no longer stands for the open code.
                    .map(|()| state.doorbell.replace(handle))
            }
        };
        let previous = match installed {
            Ok(previous) => previous,
            Err(error) => {
                bell.close().await;
                return Err(error);
            }
        };
        if let Some(mut old) = previous {
            old.stop();
        }
        tokio::spawn(doorbell::run(Arc::clone(&self.shared), bell, id, code_key, stop_rx));
        self.shared.poke();
        Ok(code)
    }

    /// Doorbell closed, every open secret forgotten. The Pod stays open.
    pub fn cancel_invitations(&self) {
        let mut state = lock(&self.shared.state);
        state.invites.cancel();
        self.shared.sync_doorbell(&mut state);
        drop(state);
        self.shared.poke();
    }

    /// The next connection that sent a well-formed `hello` in time. `None` when closed.
    pub async fn accept(&self) -> Option<Incoming> {
        self.queue.lock().await.recv().await
    }

    /// A guest was let in: close the doorbell and forget the secrets, which brought that guest.
    /// The key may connect again at any time. Once every guest seat is taken, connections from
    /// any other key are closed at once; until then the host may invite somebody else.
    pub fn admitted(&self, key: [u8; 32]) {
        let mut state = lock(&self.shared.state);
        state.invites.admit(key);
        self.shared.sync_doorbell(&mut state);
        let full = state.invites.full();
        let keys = state.invites.admitted().to_vec();
        let ids: Vec<u64> = state.slots.keys().copied().collect();
        for id in ids {
            let Some(slot) = state.slots.get(&id) else { continue };
            match &slot.conn {
                Some((_, other)) if !keys.contains(other) => {
                    if full && let Some((conn, _)) = &slot.conn {
                        conn.close(close::REFUSED.into(), b"");
                    }
                }
                Some(_) => state.uncount(id),
                None => {}
            }
        }
        drop(state);
        self.shared.poke();
    }

    /// The seat of the guest with this key is free again. New invitations can be made.
    pub fn release_seat(&self, key: [u8; 32]) {
        lock(&self.shared.state).invites.release(key);
    }

    /// What happened to invitations without anyone asking: the code ran out, three wrong proofs
    /// burned it, five failed admissions revoked everything, a link ran out, or a flood of
    /// connections was turned away. A receiver only hears what happens after it was made.
    pub fn notices(&self) -> mpsc::UnboundedReceiver<Notice> {
        let (tx, rx) = mpsc::unbounded_channel();
        lock(&self.shared.subscribers).push(tx);
        rx
    }

    /// The sockets of the Pod endpoint on this machine, with loopback in place of wildcard
    /// addresses. For tests that run without a relay and for diagnostics.
    pub fn direct_addrs(&self) -> Vec<SocketAddr> {
        net::loopback_addrs(&self.shared.endpoint)
    }

    /// The key and sockets of the doorbell, while a code is open. For tests that run without a
    /// relay.
    pub fn doorbell_addrs(&self) -> Option<([u8; 32], Vec<SocketAddr>)> {
        lock(&self.shared.state).doorbell.as_ref().map(|d| (d.key, d.addrs.clone()))
    }

    /// How many relay addresses were left out of lookup answers because they are not on the
    /// configured list.
    pub fn relays_ignored(&self) -> u64 {
        self.shared.allow.ignored()
    }

    /// Closes the endpoint and every connection. Nothing can be done with the listener after
    /// this: `accept` gives `None` and invitations fail with `Closed`.
    pub async fn close(&self) {
        self.shutdown_all();
        self.shared.endpoint.close().await;
    }

    fn shutdown_all(&self) {
        let handle = {
            let mut state = lock(&self.shared.state);
            state.closed = true;
            state.invites.cancel();
            state.doorbell.take()
        };
        if let Some(mut handle) = handle {
            handle.stop();
        }
        self.shared.shutdown.send_replace(true);
        // A code that was drawn ahead and never asked for: its endpoint is closed, too.
        if let Some(task) = lock(&self.ahead).take() {
            match tokio::runtime::Handle::try_current() {
                Ok(runtime) => {
                    runtime.spawn(async move {
                        if let Ok(Ok(drawn)) = task.await {
                            drawn.bell.close().await;
                        }
                    });
                }
                Err(_) => task.abort(),
            }
        }
    }
}

impl Drop for PodListener {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}

// ---------------------------------------------------------------------------------------------
// Tasks
// ---------------------------------------------------------------------------------------------

async fn accept_loop(shared: Arc<Shared>, queue: mpsc::Sender<Incoming>) {
    let mut shutdown = shared.shutdown.subscribe();
    loop {
        let incoming = tokio::select! {
            incoming = shared.endpoint.accept() => incoming,
            _ = async { let _ = shutdown.wait_for(|stop| *stop).await; } => return,
        };
        let Some(incoming) = incoming else { return };
        let now = Instant::now();
        let admitted;
        let verdict = {
            let mut state = lock(&shared.state);
            admitted = !state.invites.admitted().is_empty();
            // Once a guest is admitted the window is not applied: a flood of strangers must not
            // keep the guest out. The number of unadmitted connections at once still is.
            match state.gate.try_enter(now, !admitted) {
                Ok(()) => {
                    let id = state.fresh_id();
                    state.slots.insert(id, Slot { conn: None, counted: true });
                    Ok(id)
                }
                Err(denied) => {
                    let say = denied == Denied::Rate
                        && state
                            .last_rate_notice
                            .is_none_or(|at| now.duration_since(at) >= CONNECTION_WINDOW);
                    if say {
                        state.last_rate_notice = Some(now);
                    }
                    Err(say)
                }
            }
        };
        match verdict {
            Ok(id) => {
                tokio::spawn(handle_connection(Arc::clone(&shared), id, incoming, queue.clone()));
            }
            Err(say) => {
                incoming.refuse();
                if say {
                    shared.emit(&[Notice::TooManyConnections]);
                }
            }
        }
    }
}

async fn maintenance(shared: Arc<Shared>) {
    let mut shutdown = shared.shutdown.subscribe();
    loop {
        let deadline = lock(&shared.state).invites.next_deadline();
        tokio::select! {
            () = shared.wake.notified() => {}
            () = async {
                match deadline {
                    Some(at) => sleep_until(at).await,
                    None => std::future::pending::<()>().await,
                }
            } => {}
            _ = async { let _ = shutdown.wait_for(|stop| *stop).await; } => return,
        }
        let notices = {
            let mut state = lock(&shared.state);
            let notices = state.invites.expire(Instant::now());
            shared.sync_doorbell(&mut state);
            notices
        };
        shared.emit(&notices);
    }
}

/// Removes the connection from the gate's books when the task ends, however it ends.
struct SlotGuard {
    shared: Arc<Shared>,
    id: u64,
}

impl Drop for SlotGuard {
    fn drop(&mut self) {
        let mut state = lock(&self.shared.state);
        state.uncount(self.id);
        state.slots.remove(&self.id);
    }
}

/// A connection whose first frame was read and decoded.
struct Prepared {
    conn: Connection,
    send: SendStream,
    recv: RecvStream,
    reader: FrameReader,
    hello: Hello,
    remote: [u8; 32],
    exported_admission: [u8; 32],
    match_number: u16,
}

async fn handle_connection(
    shared: Arc<Shared>,
    id: u64,
    incoming: QuicIncoming,
    queue: mpsc::Sender<Incoming>,
) {
    let _guard = SlotGuard { shared: Arc::clone(&shared), id };
    let outcome = timeout(FIRST_FRAME_TIMEOUT, prepare(&shared, id, incoming)).await;
    let prepared = match outcome {
        Ok(Some(prepared)) => prepared,
        Ok(None) => return,
        Err(_elapsed) => {
            // The hello did not come in time.
            let conn = lock(&shared.state)
                .slots
                .get(&id)
                .and_then(|slot| slot.conn.as_ref().map(|(conn, _)| conn.clone()));
            if let Some(conn) = conn {
                conn.close(close::VIOLATION.into(), b"");
            }
            return;
        }
    };
    let conn = prepared.conn.clone();
    let incoming = Incoming {
        shared: Arc::clone(&shared),
        conn: prepared.conn,
        send: Some(prepared.send),
        recv: Some(prepared.recv),
        reader: Some(prepared.reader),
        hello: prepared.hello,
        remote: prepared.remote,
        exported_admission: prepared.exported_admission,
        match_number: prepared.match_number,
        checked: None,
        used: false,
    };
    if queue.send(incoming).await.is_err() {
        return;
    }
    // Keep the connection on the books until it is over.
    conn.closed().await;
}

async fn prepare(shared: &Arc<Shared>, id: u64, incoming: QuicIncoming) -> Option<Prepared> {
    let conn = incoming.await.ok()?;
    let remote = net::key_bytes(&conn.remote_id());
    let allowed = {
        let mut state = lock(&shared.state);
        let known = state.invites.admitted().contains(&remote);
        match () {
            () if state.closed => false,
            // Every seat is taken: only the guests in them may connect.
            () if state.invites.full() && !known => false,
            () => {
                if known {
                    // An admitted guest coming back does not count against the limit.
                    state.uncount(id);
                }
                if let Some(slot) = state.slots.get_mut(&id) {
                    slot.conn = Some((conn.clone(), remote));
                }
                true
            }
        }
    };
    if !allowed {
        conn.close(close::REFUSED.into(), b"");
        return None;
    }

    let Ok((send, mut recv)) = conn.accept_bi().await else { return None };
    let mut reader = FrameReader::new(MAX_FRAME_UNADMITTED);
    let hello = match read_hello(&mut recv, &mut reader).await {
        Ok(hello) => hello,
        Err(Fault::Violation) => {
            conn.close(close::VIOLATION.into(), b"");
            return None;
        }
        Err(Fault::Gone) => return None,
    };
    let (Ok(exported_admission), Ok(exported_match)) =
        (net::exported(&conn, EXPORT_ADMISSION_PROOF), net::exported(&conn, EXPORT_MATCH))
    else {
        conn.close(close::VIOLATION.into(), b"");
        return None;
    };
    Some(Prepared {
        conn,
        send,
        recv,
        reader,
        hello,
        remote,
        exported_admission,
        match_number: match_number(&exported_match),
    })
}

enum Fault {
    /// The peer broke a rule.
    Violation,
    /// The connection went away.
    Gone,
}

/// Reads the first frame, at most 4 KiB, and requires it to be a valid `hello`.
async fn read_hello(recv: &mut RecvStream, reader: &mut FrameReader) -> Result<Hello, Fault> {
    let mut buffer = [0u8; 2048];
    let payload = loop {
        match reader.next_frame() {
            Ok(Some(payload)) => break payload,
            Ok(None) => {}
            Err(_) => return Err(Fault::Violation),
        }
        match recv.read(&mut buffer).await {
            Ok(Some(n)) => reader.extend(&buffer[..n]),
            Ok(None) | Err(_) => return Err(Fault::Gone),
        }
    };
    match frame::decode::<GuestMessage>(&payload) {
        Ok(GuestMessage::Hello(hello)) => Ok(hello),
        _ => Err(Fault::Violation),
    }
}

// ---------------------------------------------------------------------------------------------
// Incoming
// ---------------------------------------------------------------------------------------------

/// A connection with a valid `hello`, waiting for the session's decision.
pub struct Incoming {
    shared: Arc<Shared>,
    conn: Connection,
    send: Option<SendStream>,
    recv: Option<RecvStream>,
    reader: Option<FrameReader>,
    hello: Hello,
    remote: [u8; 32],
    exported_admission: [u8; 32],
    match_number: u16,
    checked: Option<Admission>,
    /// Set once `accept` or `refuse` took the connection.
    used: bool,
}

impl fmt::Debug for Incoming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Incoming").field("match_number", &self.match_number).finish_non_exhaustive()
    }
}

impl Incoming {
    /// The key the guest connected with, proven by TLS.
    pub fn remote_key(&self) -> [u8; 32] {
        self.remote
    }

    /// The guest's first message.
    pub fn hello(&self) -> &Hello {
        &self.hello
    }

    /// Four digits both sides can compare, from the TLS session of this connection. Never sent.
    pub fn match_number(&self) -> u16 {
        self.match_number
    }

    /// Checks the proof in `hello` against the open secrets, in constant time. A valid pass is
    /// used up. A wrong proof is counted: the fifth revokes every invitation. Meant to be called
    /// once, when the session reaches that rule. A second call gives the first answer again.
    pub fn check_admission(&mut self) -> Admission {
        if let Some(done) = self.checked {
            return done;
        }
        let answer = self.shared.check_admission(&self.exported_admission, &self.hello);
        self.checked = Some(answer);
        answer
    }

    /// Takes the connection as a link. The reader's limit becomes the one for admitted guests.
    pub fn accept(mut self) -> Link {
        self.used = true;
        let (send, recv, reader) = (self.send.take(), self.recv.take(), self.reader.take());
        let (send, recv, reader) = (
            send.expect("the parts are only taken by accept and refuse, which consume self"),
            recv.expect("the parts are only taken by accept and refuse, which consume self"),
            reader.expect("the parts are only taken by accept and refuse, which consume self"),
        );
        Link::from_iroh(IrohLink::start(
            self.conn.clone(),
            self.remote,
            Role::Host,
            send,
            recv,
            reader,
        ))
    }

    /// Sends `refused` and closes with `close::REFUSED`.
    pub async fn refuse(mut self, reason: RefuseReason) {
        self.used = true;
        let Some(mut send) = self.send.take() else {
            self.conn.close(close::REFUSED.into(), b"");
            return;
        };
        if let Ok(bytes) = frame::encode(&HostMessage::Refused(Refused { reason }), MAX_FRAME_HOST)
            && send.write_all(&bytes).await.is_ok()
            && send.finish().is_ok()
        {
            let _ = timeout(REFUSE_FLUSH, send.stopped()).await;
        }
        self.conn.close(close::REFUSED.into(), b"");
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        if !self.used {
            self.conn.close(close::REFUSED.into(), b"");
        }
    }
}
