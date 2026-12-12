// <wtl> project: orca | file: spikes/link/src/main.rs | author: watchthelight </wtl>
//! Transport and short-code spike for gate G1.
//!
//! Question one: can two ORCA instances get an encrypted, mutually authenticated link with no
//! server of ORCA's own, see whether the link is direct or relayed, and exchange both reliable
//! frames and unreliable timing packets over it?
//!
//! Question two: can a six-character code lead a guest to the host without a server of ORCA's own?
//! The code is stretched into a key pair. The host answers under that key pair for as long as the
//! invitation is open (the "doorbell"), the guest derives the same key pair and dials it by id.
//! The Pod endpoint itself keeps an independent random key.
//!
//! Modes:
//!   selftest [--relay-only] [--code] [--pings N]   both ends in one process
//!   host     [--relay-only] [--code]               serve one guest, print the ticket (and code)
//!   join     <ticket-or-code> [--relay-only]       connect to a host started elsewhere
//!   kdf                                            time the code-stretching parameter sets
//!
//! Output is `key value` lines. IP addresses are never printed, only their class.

use std::{
    env,
    net::{IpAddr, SocketAddr},
    sync::OnceLock,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use argon2::{Algorithm, Argon2, Params, Version};
use iroh::{
    Endpoint, EndpointAddr, PublicKey, RelayUrl, SecretKey, TransportAddr,
    endpoint::{Connection, presets},
};
use tokio::{
    sync::oneshot,
    time::{sleep, timeout},
};

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const ALPN_POD: &[u8] = b"orca/spike/pod/0";
const ALPN_RDV: &[u8] = b"orca/spike/rdv/0";
/// No 0, 1, I, L or O: nothing in a code can be misread as something else.
const CODE_ALPHABET: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
const CODE_LEN: usize = 6;
/// Code stretching: memory in KiB and passes. `kdf` mode measures the alternatives.
const KDF_M_KIB: u32 = 64 * 1024;
const KDF_T: u32 = 3;
/// The host clock in this spike runs this far ahead of the guest clock when both live in one
/// process, so the offset estimate can be compared with a known truth.
const SELFTEST_SKEW_US: u64 = 250_000_000;

static EPOCH: OnceLock<Instant> = OnceLock::new();

fn mono_us() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_micros() as u64
}

fn say(key: &str, value: impl std::fmt::Display) {
    println!("{key:<30} {value}");
}

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

// ---------------------------------------------------------------------------------------------
// Address classes
// ---------------------------------------------------------------------------------------------

fn ip_class(ip: IpAddr) -> &'static str {
    match ip {
        IpAddr::V4(v4) => {
            if v4.is_loopback() {
                "same machine"
            } else if v4.is_private() || v4.is_link_local() {
                "local network"
            } else {
                "direct"
            }
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return ip_class(IpAddr::V4(v4));
            }
            let first = v6.segments()[0];
            if v6.is_loopback() {
                "same machine"
            } else if (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80 {
                "local network"
            } else {
                "direct"
            }
        }
    }
}

fn addr_class(addr: &TransportAddr) -> String {
    match addr {
        TransportAddr::Relay(url) => {
            format!(
                "relayed via {}",
                url.as_str().trim_start_matches("https://").trim_end_matches('/')
            )
        }
        TransportAddr::Ip(sa) => {
            let family = if sa.is_ipv4() { "ipv4" } else { "ipv6" };
            format!("{} ({family})", ip_class(sa.ip()))
        }
        _ => "custom transport".to_string(),
    }
}

/// The path that carries application data right now, as a class and a round-trip time.
fn selected_path(conn: &Connection) -> Option<(String, Duration)> {
    let paths = conn.paths();
    paths.iter().find(|p| p.is_selected()).map(|p| (addr_class(p.remote_addr()), p.rtt()))
}

// ---------------------------------------------------------------------------------------------
// Codes, tickets, proofs
// ---------------------------------------------------------------------------------------------

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).expect("operating system random generator");
    out
}

/// Six characters drawn uniformly: a byte is thrown away unless it falls below the largest
/// multiple of 31, so no symbol is favored.
fn random_code() -> String {
    let mut code = String::with_capacity(CODE_LEN);
    while code.len() < CODE_LEN {
        for byte in random_bytes::<16>() {
            if byte < 248 && code.len() < CODE_LEN {
                code.push(CODE_ALPHABET[(byte % 31) as usize] as char);
            }
        }
    }
    code
}

fn normalize_code(input: &str) -> Option<String> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let valid = cleaned.len() == CODE_LEN && cleaned.bytes().all(|b| CODE_ALPHABET.contains(&b));
    valid.then_some(cleaned)
}

fn utc_day() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0)
}

/// Stretches a code into the doorbell identity (first half) and a proof key (second half).
/// The day number in the salt keeps a table computed for one day from being reused on another.
fn stretch_code(code: &str, day: u64, m_kib: u32, t: u32) -> (SecretKey, [u8; 32]) {
    let params = Params::new(m_kib, t, 1, Some(64)).expect("argon2 parameters");
    let kdf = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let salt = format!("orca/spike/rdv/0/{day}");
    let mut out = [0u8; 64];
    kdf.hash_password_into(code.as_bytes(), salt.as_bytes(), &mut out).expect("argon2");
    let mut seed = [0u8; 32];
    let mut proof_key = [0u8; 32];
    seed.copy_from_slice(&out[..32]);
    proof_key.copy_from_slice(&out[32..]);
    (SecretKey::from_bytes(&seed), proof_key)
}

/// Proof that the caller holds `key`, tied to this one TLS session through the exporter, so a
/// proof captured on one connection is worthless on another.
fn session_proof(conn: &Connection, key: &[u8; 32], label: &[u8]) -> Res<[u8; 32]> {
    let mut exported = [0u8; 32];
    conn.export_keying_material(&mut exported, label, b"")
        .map_err(|e| format!("exporter: {e:?}"))?;
    Ok(*blake3::keyed_hash(key, &exported).as_bytes())
}

fn proofs_match(a: &[u8; 32], b: &[u8; 32]) -> bool {
    blake3::Hash::from_bytes(*a) == blake3::Hash::from_bytes(*b)
}

#[derive(Clone)]
struct Ticket {
    host: PublicKey,
    secret: [u8; 32],
    relay: Option<RelayUrl>,
}

impl Ticket {
    fn encode(&self) -> String {
        let secret: String = self.secret.iter().map(|b| format!("{b:02x}")).collect();
        let relay = self.relay.as_ref().map(|r| r.to_string()).unwrap_or_default();
        format!("{}:{secret}:{relay}", self.host.to_z32())
    }

    fn decode(text: &str) -> Res<Self> {
        let mut parts = text.splitn(3, ':');
        let host = PublicKey::from_z32(parts.next().ok_or("ticket: no id")?)
            .map_err(|e| format!("ticket id: {e}"))?;
        let hex = parts.next().ok_or("ticket: no secret")?;
        if hex.len() != 64 {
            return Err("ticket: secret length".into());
        }
        let mut secret = [0u8; 32];
        for (i, byte) in secret.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)?;
        }
        let relay = match parts.next() {
            Some(url) if !url.is_empty() => Some(url.parse::<RelayUrl>()?),
            _ => None,
        };
        Ok(Self { host, secret, relay })
    }

    fn addr(&self) -> EndpointAddr {
        match &self.relay {
            Some(url) => EndpointAddr::new(self.host).with_relay_url(url.clone()),
            None => EndpointAddr::new(self.host),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Endpoints
// ---------------------------------------------------------------------------------------------

/// Binds an endpoint and waits until it has a home relay. Port mapping (UPnP, NAT-PMP, PCP) is
/// compiled out of this build: it would change router configuration without asking.
async fn bind(secret: SecretKey, alpn: &[u8], relay_only: bool, label: &str) -> Res<Endpoint> {
    let started = Instant::now();
    let mut builder = Endpoint::builder(presets::N0).secret_key(secret).alpns(vec![alpn.to_vec()]);
    if relay_only {
        builder = builder.clear_ip_transports();
    }
    let endpoint = builder.bind().await.map_err(|e| format!("bind: {e}"))?;
    say(&format!("{label}.bind"), ms(started.elapsed()));
    timeout(Duration::from_secs(20), endpoint.online())
        .await
        .map_err(|_| "no home relay within 20 s")?;
    say(&format!("{label}.online"), ms(started.elapsed()));
    let addr = endpoint.addr();
    if let Some(url) = addr.relay_urls().next() {
        say(&format!("{label}.home_relay"), url.as_str().trim_start_matches("https://"));
    }
    let classes: Vec<String> =
        addr.ip_addrs().map(|sa: &SocketAddr| ip_class(sa.ip()).to_string()).collect();
    say(&format!("{label}.own_addresses"), format!("{} ({})", classes.len(), classes.join(", ")));
    Ok(endpoint)
}

// ---------------------------------------------------------------------------------------------
// Host side
// ---------------------------------------------------------------------------------------------

struct Announce {
    ticket: Ticket,
    code: Option<String>,
}

async fn run_host(
    relay_only: bool,
    with_code: bool,
    skew_us: u64,
    announce: oneshot::Sender<Announce>,
) -> Res<()> {
    let pod = bind(SecretKey::generate(), ALPN_POD, relay_only, "host").await?;
    let ticket = Ticket {
        host: pod.id(),
        secret: random_bytes::<32>(),
        relay: pod.addr().relay_urls().next().cloned(),
    };

    let code = with_code.then(random_code);
    let bell_task = match &code {
        Some(code) => {
            let (bell_key, proof_key) = stretch_code(code, utc_day(), KDF_M_KIB, KDF_T);
            let bell = bind(bell_key, ALPN_RDV, relay_only, "doorbell").await?;
            let ticket = ticket.clone();
            Some(tokio::spawn(async move { serve_doorbell(bell, proof_key, ticket).await }))
        }
        None => None,
    };
    let _ = announce.send(Announce { ticket: ticket.clone(), code });

    let incoming = pod.accept().await.ok_or("host endpoint closed")?;
    let conn = incoming.await.map_err(|e| format!("host accept: {e}"))?;

    // Admission: the guest speaks first, so a stranger who only knows the endpoint id gets
    // nothing to work with.
    let (mut send, mut recv) = conn.accept_bi().await?;
    let mut proof = [0u8; 32];
    recv.read_exact(&mut proof).await?;
    let expected = session_proof(&conn, &ticket.secret, b"orca spike admission")?;
    if !proofs_match(&proof, &expected) {
        conn.close(1u32.into(), b"admission refused");
        return Err("guest failed admission".into());
    }
    send.write_all(b"OK").await?;
    send.finish()?;
    say("host.admitted_guest", "yes");

    // Timing packets: stamp arrival and departure with the host clock and send them back.
    loop {
        let datagram = tokio::select! {
            d = conn.read_datagram() => match d { Ok(d) => d, Err(_) => break },
            _ = conn.closed() => break,
        };
        let t1 = mono_us() + skew_us;
        if datagram.len() != 13 || datagram[0] != b'P' {
            continue;
        }
        let mut reply = Vec::with_capacity(29);
        reply.extend_from_slice(&datagram);
        reply.extend_from_slice(&t1.to_le_bytes());
        reply.extend_from_slice(&(mono_us() + skew_us).to_le_bytes());
        let _ = conn.send_datagram(reply.into());
    }
    if let Some(task) = bell_task {
        task.abort();
    }
    pod.close().await;
    Ok(())
}

/// The doorbell hands the ticket to exactly one caller who proves knowledge of the code, and
/// refuses after three wrong proofs. The real design adds expiry and the host's approval.
async fn serve_doorbell(bell: Endpoint, proof_key: [u8; 32], ticket: Ticket) -> Res<()> {
    let mut failures = 0;
    while let Some(incoming) = bell.accept().await {
        let Ok(conn) = incoming.await else { continue };
        let Ok((mut send, mut recv)) = conn.accept_bi().await else { continue };
        let mut proof = [0u8; 32];
        if recv.read_exact(&mut proof).await.is_err() {
            continue;
        }
        let expected = session_proof(&conn, &proof_key, b"orca spike doorbell")?;
        if proofs_match(&proof, &expected) {
            send.write_all(ticket.encode().as_bytes()).await?;
            send.finish()?;
            conn.closed().await;
            break;
        }
        failures += 1;
        conn.close(1u32.into(), b"wrong code");
        if failures >= 3 {
            break;
        }
    }
    bell.close().await;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Guest side
// ---------------------------------------------------------------------------------------------

enum Target {
    Ticket(Ticket),
    Code(String),
}

async fn run_guest(
    target: Target,
    relay_only: bool,
    pings: u32,
    true_skew_us: Option<u64>,
) -> Res<()> {
    let guest = bind(SecretKey::generate(), ALPN_POD, relay_only, "guest").await?;

    let ticket = match target {
        Target::Ticket(ticket) => ticket,
        Target::Code(code) => ring_doorbell(&guest, &code).await?,
    };

    let dial = Instant::now();
    let conn = guest.connect(ticket.addr(), ALPN_POD).await.map_err(|e| format!("connect: {e}"))?;
    say("guest.connect", ms(dial.elapsed()));
    say("guest.authenticated_host", conn.remote_id() == ticket.host);
    if let Some((class, rtt)) = selected_path(&conn) {
        say("path.at_connect", format!("{class}, quic rtt {}", ms(rtt)));
    }

    let (mut send, mut recv) = conn.open_bi().await?;
    let admit = Instant::now();
    send.write_all(&session_proof(&conn, &ticket.secret, b"orca spike admission")?).await?;
    send.finish()?;
    let answer = recv.read_to_end(8).await?;
    say(
        "guest.admission",
        format!("{} in {}", String::from_utf8_lossy(&answer), ms(admit.elapsed())),
    );
    say("datagram.max_size", format!("{:?}", conn.max_datagram_size()));

    // Watch the path for a moment: a relayed link normally upgrades to a direct one.
    let watch = Instant::now();
    let mut last = selected_path(&conn).map(|p| p.0);
    while watch.elapsed() < Duration::from_secs(4) {
        sleep(Duration::from_millis(20)).await;
        let now = selected_path(&conn).map(|p| p.0);
        if now != last {
            say(
                "path.changed",
                format!("after {} to {}", ms(dial.elapsed()), now.clone().unwrap_or_default()),
            );
            last = now;
        }
    }
    let open: Vec<String> = conn.paths().iter().map(|p| addr_class(p.remote_addr())).collect();
    say("path.open", open.join(" | "));

    measure_clock(&conn, pings, true_skew_us).await?;

    if let Some((class, rtt)) = selected_path(&conn) {
        say("path.final", format!("{class}, quic rtt {}", ms(rtt)));
    }
    conn.close(0u32.into(), b"done");
    guest.close().await;
    Ok(())
}

/// Resolves a code to a ticket: stretch it, dial the doorbell by id alone, prove the code.
async fn ring_doorbell(guest: &Endpoint, code: &str) -> Res<Ticket> {
    let stretch = Instant::now();
    let (bell_key, proof_key) = stretch_code(code, utc_day(), KDF_M_KIB, KDF_T);
    say("code.stretch", ms(stretch.elapsed()));
    let bell_id = bell_key.public();

    // The id is all the guest has, so the address comes from the public lookup service. The
    // host's record may still be on its way there, so retry for a while.
    let started = Instant::now();
    let mut attempts = 0;
    let conn = loop {
        attempts += 1;
        match timeout(Duration::from_secs(10), guest.connect(EndpointAddr::new(bell_id), ALPN_RDV))
            .await
        {
            Ok(Ok(conn)) => break conn,
            _ if started.elapsed() < Duration::from_secs(30) => {
                sleep(Duration::from_millis(500)).await
            }
            Ok(Err(e)) => return Err(format!("doorbell unreachable: {e}").into()),
            Err(_) => return Err("doorbell unreachable: timed out".into()),
        }
    };
    say("code.doorbell_connect", format!("{} after {attempts} attempt(s)", ms(started.elapsed())));
    let (mut send, mut recv) = conn.open_bi().await?;
    send.write_all(&session_proof(&conn, &proof_key, b"orca spike doorbell")?).await?;
    send.finish()?;
    let ticket = Ticket::decode(&String::from_utf8(recv.read_to_end(512).await?)?)?;
    conn.close(0u32.into(), b"thanks");
    say("code.resolved", ms(stretch.elapsed()));
    Ok(ticket)
}

/// Four-timestamp exchange over unreliable packets. Reports round-trip times and how well the
/// clock offset can be recovered.
async fn measure_clock(conn: &Connection, pings: u32, true_skew_us: Option<u64>) -> Res<()> {
    let mut samples: Vec<(i64, i64)> = Vec::new(); // (round trip, offset) in microseconds
    for seq in 0..pings {
        let mut packet = Vec::with_capacity(13);
        packet.push(b'P');
        packet.extend_from_slice(&seq.to_le_bytes());
        packet.extend_from_slice(&mono_us().to_le_bytes());
        conn.send_datagram(packet.into())?;
        let deadline = Instant::now() + Duration::from_millis(50);
        while let Ok(Ok(reply)) = timeout(deadline - Instant::now(), conn.read_datagram()).await {
            let t3 = mono_us() as i64;
            if reply.len() != 29 {
                continue;
            }
            let t0 = u64::from_le_bytes(reply[5..13].try_into()?) as i64;
            let t1 = u64::from_le_bytes(reply[13..21].try_into()?) as i64;
            let t2 = u64::from_le_bytes(reply[21..29].try_into()?) as i64;
            samples.push(((t3 - t0) - (t2 - t1), ((t1 - t0) + (t2 - t3)) / 2));
            if Instant::now() >= deadline {
                break;
            }
        }
    }
    say("clock.sent", pings);
    say("clock.answered", samples.len());
    if samples.is_empty() {
        return Ok(());
    }
    let mut rtts: Vec<i64> = samples.iter().map(|s| s.0).collect();
    rtts.sort_unstable();
    let pick = |q: f64| rtts[((rtts.len() - 1) as f64 * q).round() as usize] as f64 / 1000.0;
    say(
        "clock.round_trip",
        format!(
            "min {:.2} / median {:.2} / p95 {:.2} / max {:.2} ms",
            pick(0.0),
            pick(0.5),
            pick(0.95),
            pick(1.0)
        ),
    );
    let best = samples.iter().min_by_key(|s| s.0).expect("at least one sample");
    let offsets: Vec<i64> = samples.iter().map(|s| s.1).collect();
    let spread = offsets.iter().max().unwrap_or(&0) - offsets.iter().min().unwrap_or(&0);
    say("clock.offset_spread_all", format!("{:.2} ms", spread as f64 / 1000.0));
    if let Some(truth) = true_skew_us {
        let error = best.1 - truth as i64;
        say(
            "clock.offset_error_best",
            format!(
                "{:+.3} ms (lowest round trip sample against the known offset)",
                error as f64 / 1000.0
            ),
        );
        let mut errors: Vec<i64> = offsets.iter().map(|o| (o - truth as i64).abs()).collect();
        errors.sort_unstable();
        say(
            "clock.offset_error_worst",
            format!("{:.3} ms", *errors.last().unwrap_or(&0) as f64 / 1000.0),
        );
    } else {
        say("clock.offset_best", format!("{:.3} ms", best.1 as f64 / 1000.0));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Modes
// ---------------------------------------------------------------------------------------------

fn time_kdf() {
    say("kdf.cores", std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1));
    for (m_mib, t) in [(19u32, 2u32), (64, 3), (128, 3), (256, 2), (256, 4)] {
        let mut runs: Vec<Duration> = (0..5)
            .map(|_| {
                let started = Instant::now();
                let _ = stretch_code("K7VX4P", 20_000, m_mib * 1024, t);
                started.elapsed()
            })
            .collect();
        runs.sort_unstable();
        say(
            &format!("kdf.argon2id m={m_mib}MiB t={t} p=1"),
            format!("median {} of 5", ms(runs[2])),
        );
    }
    let codes: std::collections::HashSet<String> = (0..10_000).map(|_| random_code()).collect();
    say("code.sample", random_code());
    say("code.distinct_in_10000", codes.len());
    say("code.space", format!("31^6 = {} ({:.1} bits)", 31u64.pow(6), (31f64.powi(6)).log2()));
}

#[tokio::main]
async fn main() -> Res<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let pings = args
        .iter()
        .position(|a| a == "--pings")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let relay_only = has("--relay-only");
    mono_us();

    match args.first().map(String::as_str) {
        Some("kdf") => time_kdf(),
        Some("selftest") => {
            say("mode", format!("selftest relay_only={relay_only} code={}", has("--code")));
            let (tx, rx) = oneshot::channel();
            let host = tokio::spawn(run_host(relay_only, has("--code"), SELFTEST_SKEW_US, tx));
            let announce = rx.await.map_err(|_| "host did not start")?;
            let target = match announce.code {
                Some(code) => Target::Code(code),
                None => Target::Ticket(announce.ticket),
            };
            run_guest(target, relay_only, pings, Some(SELFTEST_SKEW_US)).await?;
            let _ = timeout(Duration::from_secs(5), host).await;
        }
        Some("host") => {
            let (tx, rx) = oneshot::channel();
            let host = tokio::spawn(run_host(relay_only, has("--code"), 0, tx));
            let announce = rx.await.map_err(|_| "host did not start")?;
            say("ticket", announce.ticket.encode());
            if let Some(code) = announce.code {
                say("code", code);
            }
            host.await??;
        }
        Some("join") => {
            let arg = args.get(1).ok_or("join needs a ticket or a code")?;
            let target = match normalize_code(arg) {
                Some(code) => Target::Code(code),
                None => Target::Ticket(Ticket::decode(arg)?),
            };
            run_guest(target, relay_only, pings, None).await?;
        }
        _ => {
            eprintln!(
                "usage: orca-spike-link selftest|host|join <ticket-or-code>|kdf [--relay-only] [--code] [--pings N]"
            );
            std::process::exit(2);
        }
    }
    Ok(())
}
