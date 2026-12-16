// <wtl> project: orca | file: crates/engine/src/memory.rs | author: watchthelight </wtl>
//! A network in memory for tests of the engine: one host's door and any number of dialers, joined
//! by `orca_transport::memory_pair` links.
//!
//! It keeps the rules the real transport keeps, as far as the engine can see them: one link
//! secret and one code are open at a time, a code is used up by the join it lets through, a wrong
//! code reaches nobody, and once every guest seat is taken only the guests' keys get through. Nothing here is
//! encrypted or proven. A result obtained with it is a simulation.

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use async_trait::async_trait;
use orca_protocol::{
    GuestMessage, Hello, HostAt, HostMessage, PeerKey, Proof, RefuseReason, Refused, close,
    frame::{self, MAX_FRAME_HOST},
    invite::{Code, Invitation, SECRET_LEN, Ticket},
};
use orca_transport::{
    Admission, Conditions, DialError, Dialed, FIRST_FRAME_TIMEOUT, HostAddress, Link,
    MemoryControl, Notice, TransportError, memory_pair,
};
use tokio::{
    sync::{Mutex as AsyncMutex, mpsc},
    time::timeout,
};

use crate::net::{Caller, Dialer, Entrance};

/// Guests a Pod takes besides its host.
const GUEST_SEATS: usize = orca_protocol::SEATS - 1;

/// The key of the host in a memory network.
pub const MEMORY_HOST_KEY: [u8; 32] = [0x48; 32];

/// A network in memory. Clones are the same network.
#[derive(Clone, Debug)]
pub struct MemoryNet {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct Shared {
    /// The key this host is reached by.
    key: [u8; 32],
    /// Every host of the network by its key, so that a guest finds the one a Pod moved to.
    hosts: Hosts,
    state: Mutex<State>,
    arrivals: AsyncMutex<mpsc::UnboundedReceiver<Arrival>>,
}

type Hosts = Arc<Mutex<Vec<([u8; 32], std::sync::Weak<Shared>)>>>;

#[derive(Debug)]
struct State {
    conditions: Conditions,
    door: Option<mpsc::UnboundedSender<Arrival>>,
    link: Option<[u8; SECRET_LEN]>,
    code: Option<Code>,
    /// The keys of the guests who were let in, two at most.
    seats: Vec<[u8; 32]>,
    reachable: bool,
    drawn: u64,
    controls: Vec<MemoryControl>,
    subscribers: Vec<mpsc::UnboundedSender<Notice>>,
}

#[derive(Debug)]
struct Arrival {
    link: Link,
    key: [u8; 32],
    proven: Admission,
    match_number: u16,
}

impl MemoryNet {
    /// A network whose links behave as `conditions` say.
    pub fn new(conditions: Conditions) -> Self {
        Self::host(MEMORY_HOST_KEY, Arc::new(Mutex::new(Vec::new())), conditions)
    }

    /// Another host in the same network, reached by `key`: where a guest who takes a Pod over
    /// listens (minor 8). Its door is its own; the guests' endpoints reach both.
    pub fn another(&self, key: [u8; 32]) -> Self {
        let conditions = lock(&self.shared.state).conditions;
        Self::host(key, Arc::clone(&self.shared.hosts), conditions)
    }

    fn host(key: [u8; 32], hosts: Hosts, conditions: Conditions) -> Self {
        let (door, arrivals) = mpsc::unbounded_channel();
        let net = Self {
            shared: Arc::new(Shared {
                key,
                hosts: Arc::clone(&hosts),
                state: Mutex::new(State {
                    conditions,
                    door: Some(door),
                    link: None,
                    code: None,
                    seats: Vec::new(),
                    reachable: true,
                    drawn: 0,
                    controls: Vec::new(),
                    subscribers: Vec::new(),
                }),
                arrivals: AsyncMutex::new(arrivals),
            }),
        };
        lock(&hosts).push((key, Arc::downgrade(&net.shared)));
        net
    }

    /// The host's door.
    pub fn entrance(&self) -> MemoryEntrance {
        MemoryEntrance { shared: Arc::clone(&self.shared) }
    }

    /// A guest's endpoint with this key.
    pub fn dialer(&self, key: [u8; 32]) -> MemoryDialer {
        MemoryDialer { shared: Arc::clone(&self.shared), key }
    }

    /// How links made from now on behave.
    pub fn set_conditions(&self, conditions: Conditions) {
        lock(&self.shared.state).conditions = conditions;
    }

    /// While off, every dial fails as if the host could not be found.
    pub fn set_reachable(&self, reachable: bool) {
        lock(&self.shared.state).reachable = reachable;
    }

    /// The control of the link made last, to disturb or cut it.
    pub fn last_link(&self) -> Option<MemoryControl> {
        lock(&self.shared.state).controls.last().cloned()
    }

    /// How many links were made.
    pub fn links_made(&self) -> usize {
        lock(&self.shared.state).controls.len()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic while the lock was held leaves plain data behind, which is still usable.
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Shared {
    /// The host with this key, the one that was made last.
    fn host_of(&self, key: [u8; 32]) -> Option<Arc<Self>> {
        lock(&self.hosts)
            .iter()
            .rev()
            .find(|(of, _)| *of == key)
            .and_then(|(_, host)| host.upgrade())
    }

    fn connect(&self, key: [u8; 32], proven: Admission) -> Result<Dialed, DialError> {
        let mut state = lock(&self.state);
        if !state.reachable {
            return Err(DialError::Unreachable("no path to the host".into()));
        }
        let Some(door) = state.door.clone() else {
            return Err(DialError::Unreachable("the host is gone".into()));
        };
        let (host, guest, control) = memory_pair(state.conditions);
        state.controls.push(control);
        let number = u16::try_from(state.controls.len() % 10_000).unwrap_or(0);
        if state.seats.len() >= GUEST_SEATS && !state.seats.contains(&key) {
            // Every seat belongs to somebody else: the endpoint closes this connection by itself.
            host.close(close::REFUSED);
            return Err(DialError::Refused);
        }
        door.send(Arrival { link: host, key, proven, match_number: number })
            .map_err(|_| DialError::Unreachable("the host is gone".into()))?;
        Ok(Dialed {
            link: guest,
            proof: None,
            match_number: number,
            host: HostAddress { key: self.key, relay: None },
            relay_ignored: false,
        })
    }

    fn notify(&self, notice: Notice) {
        lock(&self.state).subscribers.retain(|subscriber| subscriber.send(notice).is_ok());
    }
}

// ---------------------------------------------------------------------------------------------
// The host's door
// ---------------------------------------------------------------------------------------------

/// The host's door in a memory network.
#[derive(Clone, Debug)]
pub struct MemoryEntrance {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct MemoryCaller {
    shared: Arc<Shared>,
    link: Link,
    hello: Hello,
    key: [u8; 32],
    proven: Admission,
    match_number: u16,
}

#[async_trait]
impl Caller for MemoryCaller {
    fn remote_key(&self) -> [u8; 32] {
        self.key
    }

    fn hello(&self) -> &Hello {
        &self.hello
    }

    fn match_number(&self) -> u16 {
        self.match_number
    }

    fn check_admission(&mut self) -> Admission {
        if self.proven == Admission::Code {
            // A pass from the doorbell works once.
            lock(&self.shared.state).code = None;
        }
        self.proven
    }

    fn accept(self: Box<Self>) -> Link {
        self.link
    }

    async fn refuse(self: Box<Self>, reason: RefuseReason) {
        if let Ok(bytes) = frame::encode(&HostMessage::Refused(Refused { reason }), MAX_FRAME_HOST)
        {
            let _ = self.link.send(bytes).await;
        }
        self.link.close(close::REFUSED);
    }
}

#[async_trait]
impl Entrance for MemoryEntrance {
    async fn accept(&self) -> Option<Box<dyn Caller>> {
        let mut arrivals = self.shared.arrivals.lock().await;
        loop {
            let arrival = arrivals.recv().await?;
            let first = timeout(FIRST_FRAME_TIMEOUT, arrival.link.recv()).await;
            let Ok(Ok(payload)) = first else { continue };
            let Ok(GuestMessage::Hello(hello)) = frame::decode::<GuestMessage>(&payload) else {
                arrival.link.close(close::VIOLATION);
                continue;
            };
            return Some(Box::new(MemoryCaller {
                shared: Arc::clone(&self.shared),
                link: arrival.link,
                hello,
                key: arrival.key,
                proven: arrival.proven,
                match_number: arrival.match_number,
            }));
        }
    }

    fn admitted(&self, key: [u8; 32]) {
        let mut state = lock(&self.shared.state);
        if !state.seats.contains(&key) {
            state.seats.push(key);
        }
        state.link = None;
        state.code = None;
    }

    fn release_seat(&self, key: [u8; 32]) {
        lock(&self.shared.state).seats.retain(|seat| *seat != key);
    }

    fn open_link(&self) -> Result<String, TransportError> {
        let mut state = lock(&self.shared.state);
        if state.door.is_none() {
            return Err(TransportError::Closed);
        }
        if state.seats.len() >= GUEST_SEATS {
            return Err(TransportError::SeatTaken);
        }
        state.drawn += 1;
        let mut secret = [0u8; SECRET_LEN];
        secret[..8].copy_from_slice(&state.drawn.to_be_bytes());
        let ticket = Ticket { host: self.shared.key, secret, relay: None };
        let link = Invitation::Ticket(ticket)
            .link()
            .map_err(|error| TransportError::Invitation(error.to_string()))?;
        state.link = Some(secret);
        Ok(link)
    }

    async fn open_code(&self, lifetime: Duration) -> Result<Code, TransportError> {
        let code = {
            let mut state = lock(&self.shared.state);
            if state.door.is_none() {
                return Err(TransportError::Closed);
            }
            if state.seats.len() >= GUEST_SEATS {
                return Err(TransportError::SeatTaken);
            }
            state.drawn += 1;
            let mut seed = state.drawn;
            let code = Code::from_random_bytes(|buffer| {
                for byte in buffer {
                    seed = seed
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    *byte = (seed >> 33) as u8;
                }
            })
            .map_err(|_| TransportError::Random)?;
            state.code = Some(code);
            code
        };
        let shared = Arc::clone(&self.shared);
        let drawn = code;
        tokio::spawn(async move {
            tokio::time::sleep(lifetime).await;
            let expired = {
                let mut state = lock(&shared.state);
                let same = state.code.as_ref() == Some(&drawn);
                if same {
                    state.code = None;
                }
                same
            };
            if expired {
                shared.notify(Notice::CodeExpired);
            }
        });
        Ok(code)
    }

    fn cancel_invitations(&self) {
        let mut state = lock(&self.shared.state);
        state.link = None;
        state.code = None;
    }

    fn notices(&self) -> mpsc::UnboundedReceiver<Notice> {
        let (tx, rx) = mpsc::unbounded_channel();
        lock(&self.shared.state).subscribers.push(tx);
        rx
    }

    fn address(&self) -> HostAt {
        HostAt { key: PeerKey(self.shared.key), relay: None }
    }

    async fn close(&self) {
        let controls = {
            let mut state = lock(&self.shared.state);
            state.door = None;
            state.link = None;
            state.code = None;
            state.controls.clone()
        };
        // Whatever is still connected ends with the endpoint.
        for control in controls {
            control.close_host(close::NORMAL);
        }
        self.shared.arrivals.lock().await.close();
    }
}

// ---------------------------------------------------------------------------------------------
// The guest's endpoint
// ---------------------------------------------------------------------------------------------

/// A guest's endpoint in a memory network.
#[derive(Clone, Debug)]
pub struct MemoryDialer {
    shared: Arc<Shared>,
    key: [u8; 32],
}

#[async_trait]
impl Dialer for MemoryDialer {
    async fn dial(&self, invitation: &Invitation) -> Result<Dialed, DialError> {
        // A link names its host. A code is asked of the host this endpoint was made for.
        let host = match invitation {
            Invitation::Ticket(ticket) => self
                .shared
                .host_of(ticket.host)
                .ok_or_else(|| DialError::Unreachable("no such host".into()))?,
            _ => Arc::clone(&self.shared),
        };
        let proven = {
            let state = lock(&host.state);
            match invitation {
                // A code that is not open reaches no doorbell at all.
                Invitation::Code(code) if state.code.as_ref() == Some(code) => Admission::Code,
                Invitation::Code(_) => return Err(DialError::CodeRejected),
                Invitation::Ticket(ticket) if state.link == Some(ticket.secret) => Admission::Link,
                Invitation::Ticket(_) => Admission::Invalid,
                // The shell opens short links before it dials, as with the real transport.
                Invitation::Short(_) => {
                    return Err(DialError::Local("a short link has to be opened first".into()));
                }
            }
        };
        let mut dialed = host.connect(self.key, proven)?;
        // The session only needs a proof to be there. What it proves was settled above.
        dialed.proof = Some(Proof(self.key));
        Ok(dialed)
    }

    async fn redial(&self, host: &HostAddress) -> Result<Dialed, DialError> {
        let Some(host) = self.shared.host_of(host.key) else {
            return Err(DialError::Unreachable("no such host".into()));
        };
        host.connect(self.key, Admission::Invalid)
    }

    fn key(&self) -> [u8; 32] {
        self.key
    }

    async fn close(&self) {}
}
