// <wtl> project: orca | file: crates/transport/src/guest.rs | author: watchthelight </wtl>
//! The guest's side: one endpoint that dials a doorbell, then a Pod.

use std::{
    collections::HashMap,
    fmt,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use iroh::{Endpoint, EndpointAddr, SecretKey};
use orca_protocol::{
    ALPN_DOORBELL, ALPN_POD, Proof, close,
    frame::FrameReader,
    invite::{
        Code, EXPORT_ADMISSION_PROOF, EXPORT_MATCH, Invitation, Stretched, Ticket, admission_proof,
        candidate_days, match_number, stretch,
    },
};
use tokio::{
    sync::Semaphore,
    task::JoinSet,
    time::{Instant, sleep, timeout},
};

use crate::{
    config::{Config, RelayAllow},
    doorbell,
    error::{DialError, TransportError},
    iroh_link::{IrohLink, Role, lock},
    link::Link,
    net::{self, Spec},
};

/// How long one connection attempt to a Pod may take.
const CONNECT_WAIT: Duration = Duration::from_secs(20);
/// How long the guest keeps ringing doorbells before it gives up, by default.
const DOORBELL_PATIENCE: Duration = Duration::from_secs(15);
/// Pause between two rings at a doorbell that was not found.
const RETRY_PAUSE: Duration = Duration::from_millis(500);

/// Where a Pod can be found again: its key, and the relay the invitation named, if that relay is
/// on the configured list.
#[derive(Clone, PartialEq, Eq)]
pub struct HostAddress {
    /// Public key of the Pod endpoint.
    pub key: [u8; 32],
    /// The relay to try first.
    pub relay: Option<String>,
}

impl fmt::Debug for HostAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostAddress").finish_non_exhaustive()
    }
}

/// A connected link with what the session needs to say hello.
#[derive(Debug)]
pub struct Dialed {
    /// The control stream, ready for `hello`. The guest reads frames up to `MAX_FRAME_HOST`.
    pub link: Link,
    /// The admission proof for this connection, to put in `hello.admit`. `None` after
    /// `redial`: a returning guest says `seat` instead.
    pub proof: Option<Proof>,
    /// Four digits for the guest's screen, the same the host's screen shows.
    pub match_number: u16,
    /// Where to dial again.
    pub host: HostAddress,
    /// True when the invitation named a relay that is not on the configured list, and the host
    /// was looked up by its key instead.
    pub relay_ignored: bool,
}

/// The guest's endpoint.
pub struct GuestEndpoint {
    endpoint: Endpoint,
    allow: RelayAllow,
    hints: Mutex<HashMap<[u8; 32], Vec<SocketAddr>>>,
    patience: Mutex<Duration>,
    stretching: Arc<Semaphore>,
}

impl fmt::Debug for GuestEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GuestEndpoint").finish_non_exhaustive()
    }
}

impl GuestEndpoint {
    /// Binds an endpoint that only dials. It publishes nothing.
    pub async fn bind(config: &Config) -> Result<Self, TransportError> {
        let allow = RelayAllow::new(&config.relays)?;
        let endpoint = net::bind(Spec {
            config,
            allow: &allow,
            secret: SecretKey::generate(),
            alpn: None,
            publish: false,
        })
        .await?;
        Ok(Self {
            endpoint,
            allow,
            hints: Mutex::new(HashMap::new()),
            patience: Mutex::new(DOORBELL_PATIENCE),
            stretching: Arc::new(Semaphore::new(1)),
        })
    }

    /// Socket addresses to try for an endpoint key, besides what lookup finds. Used by tests that
    /// run without relays.
    pub fn add_addresses(&self, key: [u8; 32], addrs: Vec<SocketAddr>) {
        lock(&self.hints).insert(key, addrs);
    }

    /// How long `dial` keeps ringing doorbells for a code.
    #[must_use]
    pub fn with_doorbell_patience(self, patience: Duration) -> Self {
        *lock(&self.patience) = patience;
        self
    }

    /// How many relay addresses from tickets and lookup answers were left out because they are
    /// not on the configured list.
    pub fn relays_ignored(&self) -> u64 {
        self.allow.ignored()
    }

    /// Connects with an invitation: a link's ticket, or a typed code.
    pub async fn dial(&self, invitation: &Invitation) -> Result<Dialed, DialError> {
        match invitation {
            Invitation::Ticket(ticket) => self.dial_ticket(ticket).await,
            Invitation::Code(code) => {
                let ticket = self.ring(code).await?;
                self.dial_ticket(&ticket).await
            }
            // A short link stands for a ticket the report service keeps. The shell fetches it
            // and dials the ticket; the transport itself contacts nothing but the Pod.
            Invitation::Short(_) => {
                Err(DialError::Local("a short link has to be opened before it is dialled".into()))
            }
        }
    }

    /// The public key of this endpoint: what a host sees a guest connect with.
    pub fn key(&self) -> [u8; 32] {
        net::key_bytes(&self.endpoint.id())
    }

    /// Connects to a Pod this guest was in before, with no invitation.
    pub async fn redial(&self, host: &HostAddress) -> Result<Dialed, DialError> {
        let before = self.allow.ignored();
        let relay = host.relay.as_deref().and_then(|text| self.allow.check_text(text));
        let (link, _, number) = self.connect_pod(host.key, relay, None).await?;
        Ok(Dialed {
            link,
            proof: None,
            match_number: number,
            host: host.clone(),
            relay_ignored: self.allow.ignored() > before,
        })
    }

    /// Closes the endpoint. Dialing fails after this.
    pub async fn close(&self) {
        self.endpoint.close().await;
    }

    async fn dial_ticket(&self, ticket: &Ticket) -> Result<Dialed, DialError> {
        let before = self.allow.ignored();
        let relay_text = ticket.relay.clone();
        let relay = relay_text.as_deref().and_then(|text| self.allow.check_text(text));
        let ignored = self.allow.ignored() > before;
        let (link, proof, number) =
            self.connect_pod(ticket.host, relay.clone(), Some(ticket.secret)).await?;
        Ok(Dialed {
            link,
            proof,
            match_number: number,
            host: HostAddress { key: ticket.host, relay: relay.map(|url| url.to_string()) },
            relay_ignored: ignored,
        })
    }

    fn address(
        &self,
        key: [u8; 32],
        relay: Option<iroh::RelayUrl>,
    ) -> Result<EndpointAddr, DialError> {
        let id = net::endpoint_id(&key).map_err(DialError::Local)?;
        let mut addr = EndpointAddr::new(id);
        if let Some(url) = relay {
            addr = addr.with_relay_url(url);
        }
        if let Some(hints) = lock(&self.hints).get(&key) {
            for socket in hints {
                addr = addr.with_ip_addr(*socket);
            }
        }
        Ok(addr)
    }

    /// Opens the control stream to a Pod. Returns the link, the admission proof (when a secret
    /// was given) and the match number.
    async fn connect_pod(
        &self,
        key: [u8; 32],
        relay: Option<iroh::RelayUrl>,
        secret: Option<[u8; 16]>,
    ) -> Result<(Link, Option<Proof>, u16), DialError> {
        let addr = self.address(key, relay)?;
        let conn = timeout(CONNECT_WAIT, self.endpoint.connect(addr, ALPN_POD))
            .await
            .map_err(|_| DialError::Timeout)?
            .map_err(|e| DialError::Unreachable(e.to_string()))?;
        let exported_admission =
            net::exported(&conn, EXPORT_ADMISSION_PROOF).map_err(DialError::Local)?;
        let exported_match = net::exported(&conn, EXPORT_MATCH).map_err(DialError::Local)?;
        let (send, recv) = conn
            .open_bi()
            .await
            .map_err(|e| DialError::Unreachable(format!("control stream: {e}")))?;
        let proof = secret.map(|secret| admission_proof(&secret, &exported_admission));
        let reader = FrameReader::new(Role::Guest.recv_limit());
        let link = Link::from_iroh(IrohLink::start(conn, key, Role::Guest, send, recv, reader));
        Ok((link, proof, match_number(&exported_match)))
    }

    /// Stretches the code for each candidate day and rings all three doorbells, today first.
    /// The first to answer with a ticket wins.
    async fn ring(&self, code: &Code) -> Result<Ticket, DialError> {
        let patience = *lock(&self.patience);
        let deadline = Instant::now() + patience;
        let days = candidate_days(net::unix_now());
        let mut attempts: JoinSet<Result<Ticket, Attempt>> = JoinSet::new();
        for day in days {
            // One stretch at a time: each takes 64 MiB. Today's is ready first and starts
            // ringing while the others are still being worked out.
            let permit = Arc::clone(&self.stretching)
                .acquire_owned()
                .await
                .map_err(|_| DialError::Local("stretching stopped".into()))?;
            let owned = *code;
            let stretched: Stretched = tokio::task::spawn_blocking(move || stretch(&owned, day))
                .await
                .map_err(|e| DialError::Local(e.to_string()))?
                .map_err(|e| DialError::Local(e.to_string()))?;
            drop(permit);
            let key = {
                let secret = SecretKey::from_bytes(&stretched.doorbell_secret);
                net::key_bytes(&secret.public())
            };
            let addr = self.address(key, None)?;
            let endpoint = self.endpoint.clone();
            attempts.spawn(ring_one(endpoint, addr, stretched.code_key, deadline));
        }
        let mut rejected = false;
        loop {
            let next =
                timeout(deadline.saturating_duration_since(Instant::now()), attempts.join_next())
                    .await;
            match next {
                Err(_elapsed) => break,
                Ok(None) => break,
                Ok(Some(Ok(Ok(ticket)))) => {
                    attempts.abort_all();
                    return Ok(ticket);
                }
                Ok(Some(Ok(Err(Attempt::Rejected)))) => rejected = true,
                Ok(Some(Ok(Err(Attempt::Absent)) | Err(_))) => {}
            }
        }
        attempts.abort_all();
        if rejected { Err(DialError::CodeRejected) } else { Err(DialError::Timeout) }
    }
}

/// How one doorbell attempt ended without a ticket.
enum Attempt {
    /// Nobody was there before the deadline.
    Absent,
    /// Somebody answered, and turned the guest away.
    Rejected,
}

async fn ring_one(
    endpoint: Endpoint,
    addr: EndpointAddr,
    code_key: [u8; 32],
    deadline: Instant,
) -> Result<Ticket, Attempt> {
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Attempt::Absent);
        }
        match timeout(left, endpoint.connect(addr.clone(), ALPN_DOORBELL)).await {
            Err(_) => return Err(Attempt::Absent),
            Ok(Err(_)) => sleep(RETRY_PAUSE).await,
            Ok(Ok(conn)) => {
                let outcome = doorbell::read_ticket(&conn, &code_key).await;
                conn.close(close::NORMAL.into(), b"");
                return outcome.map_err(|_| Attempt::Rejected);
            }
        }
    }
}
