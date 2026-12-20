// <wtl> project: orca | file: crates/engine/src/utc.rs | author: watchthelight </wtl>
//! Map Pod microseconds to UTC without reading or changing the system wall clock.
//! See docs/design/discord-alignment.md for the limits of public NTP.
use crate::Clock;
use orca_protocol::clock::UtcAnchor;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::net::{UdpSocket, lookup_host};
use tokio::sync::watch;
use tokio::time::timeout;

const NIST: &str = "time.nist.gov";
const CHECK: &str = "time.cloudflare.com";
const FIRST_INTERVAL: Duration = Duration::from_secs(8);
const NORMAL_INTERVAL: Duration = Duration::from_secs(32);
static NEXT_QUERY: Mutex<Option<Instant>> = Mutex::new(None);

/// One worker for the local participant. Closing the Pod cancels pending DNS and UDP work.
#[derive(Default)]
pub(crate) struct Reference {
    worker: Option<(tokio::task::JoinHandle<()>, watch::Receiver<Option<UtcAnchor>>)>,
}

impl Drop for Reference {
    fn drop(&mut self) {
        if let Some((task, _)) = self.worker.take() {
            task.abort();
        }
    }
}

impl Reference {
    pub(crate) fn update(&mut self, clock: Clock, enabled: bool) -> Option<UtcAnchor> {
        if !enabled {
            *self = Self::default();
            return None;
        }
        let (_, rx) = self.worker.get_or_insert_with(|| {
            let (tx, rx) = watch::channel(None);
            (tokio::spawn(run(clock, tx)), rx)
        });
        (*rx.borrow()).filter(|a| clock.micros().abs_diff(a.measured_us) <= 75_000_000)
    }
}

// Limit across role changes, Pod changes and rapid toggles. NIST allows at most
// one request every four seconds. Include DNS time in the margin between sends.
fn reserve() -> Option<Duration> {
    let mut next = NEXT_QUERY.lock().ok()?;
    let now = Instant::now();
    if let Some(delay) = next.and_then(|t| t.checked_duration_since(now)) {
        return Some(delay);
    }
    *next = Some(now + FIRST_INTERVAL);
    None
}

async fn run(clock: Clock, tx: watch::Sender<Option<UtcAnchor>>) {
    let mut previous = None;
    loop {
        if let Some(wait) = reserve() {
            tokio::time::sleep(wait).await;
            continue;
        }
        let (nist, check) = tokio::join!(query(clock, NIST), query(clock, CHECK));
        if matches!(nist, Reply::Stop) || matches!(check, Reply::Stop) {
            // Respect a server's refusal or rate limit for the rest of this run.
            tx.send_replace(None);
            return;
        }
        let sample = match (nist, check) {
            (Reply::Time(a), Reply::Time(b)) => combine(a, b),
            _ => None,
        };
        let confirmed = previous.zip(sample).and_then(|(old, new)| combine(old, new));
        previous = sample;
        tx.send_replace(confirmed);
        let delay =
            if sample.is_some() && confirmed.is_none() { FIRST_INTERVAL } else { NORMAL_INTERVAL };
        tokio::time::sleep(delay).await;
    }
}

/// Intersect independent intervals. Reject disagreement instead of averaging
/// across it. At most two rounds contribute, so old samples cannot accumulate.
fn combine(a: UtcAnchor, b: UtcAnchor) -> Option<UtcAnchor> {
    let now = a.measured_us.max(b.measured_us);
    let interval = |s: UtcAnchor| {
        let error = u64::from(s.uncertainty_us) + (now - s.measured_us).div_ceil(10_000);
        (s.unix_zero_us.saturating_sub(error), s.unix_zero_us.saturating_add(error))
    };
    let (a0, a1) = interval(a);
    let (b0, b1) = interval(b);
    let (low, high) = (a0.max(b0), a1.min(b1));
    let width = high.checked_sub(low)?;
    Some(UtcAnchor {
        measured_us: now,
        unix_zero_us: u64::midpoint(low, high),
        uncertainty_us: u32::try_from(width.div_ceil(2).max(1000)).ok()?,
    })
}

#[derive(Debug, PartialEq)]
enum Reply {
    Missing,
    Stop,
    Time(UtcAnchor),
}

fn public(ip: IpAddr) -> bool {
    let ip = ip.to_canonical();
    if orca_transport::classify_ip(ip) != orca_transport::PathKind::Direct {
        return false;
    }
    match ip {
        IpAddr::V4(v) => {
            let [a, b, ..] = v.octets();
            a != 0
                && a < 224
                && !v.is_documentation()
                && !(a == 100 && (64..128).contains(&b))
                && !(a == 198 && matches!(b, 18 | 19))
        }
        IpAddr::V6(v) => v.segments()[0] & 0xe000 == 0x2000 && v.segments()[..2] != [0x2001, 0xdb8],
    }
}

async fn query(clock: Clock, name: &str) -> Reply {
    timeout(Duration::from_secs(2), exchange(clock, name))
        .await
        .ok()
        .flatten()
        .unwrap_or(Reply::Missing)
}

async fn exchange(clock: Clock, name: &str) -> Option<Reply> {
    let addresses = lookup_host((name, 123)).await.ok()?;
    for addr in addresses.filter(|addr| public(addr.ip())) {
        let bind = if addr.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
        let Ok(socket) = UdpSocket::bind(bind).await else { continue };
        if socket.connect(addr).await.is_err() {
            continue;
        }
        let mut request = [0_u8; 48];
        request[0] = 0x23; // NTPv4, client. Random origin, no machine timestamp or Pod data.
        getrandom::fill(&mut request[40..]).ok()?;
        let mut bytes = [0_u8; 512];
        let start = clock.micros();
        socket.send(&request).await.ok()?;
        let len = socket.recv(&mut bytes).await.ok()?;
        let end = clock.micros();
        return Some(read(&bytes[..len], &request, start, end));
    }
    None
}

// Unfold the 2036 wrap into the era starting in 2020. No PC clock required.
fn unix_us(stamp: &[u8]) -> Option<u64> {
    let seconds = u32::from_be_bytes(stamp.get(..4)?.try_into().ok()?);
    let fraction = u32::from_be_bytes(stamp.get(4..8)?.try_into().ok()?);
    let unix = 1_577_836_800 + u64::from(seconds.wrapping_sub(3_786_825_600));
    Some(unix * 1_000_000 + ((u64::from(fraction) * 1_000_000) >> 32))
}

fn read(bytes: &[u8], request: &[u8; 48], start: u64, end: u64) -> Reply {
    if bytes.len() != 48
        || bytes[0] & 7 != 4
        || !matches!((bytes[0] >> 3) & 7, 3 | 4)
        || bytes[24..32] != request[40..48]
    {
        return Reply::Missing;
    }
    if bytes[1] == 0 {
        return Reply::Stop;
    }
    if bytes[0] >> 6 != 0 || bytes[1] > 15 {
        return Reply::Missing;
    }
    decode(bytes, start, end).map_or(Reply::Missing, Reply::Time)
}

fn decode(bytes: &[u8], start: u64, end: u64) -> Option<UtcAnchor> {
    if bytes[32..40] == [0; 8] || bytes[40..48] == [0; 8] {
        return None;
    }
    let received = unix_us(&bytes[32..40])?;
    let sent = unix_us(&bytes[40..48])?;
    let rtt = end.checked_sub(start)?.checked_sub(sent.checked_sub(received)?)?;
    // RFC 5905 root delay (signed) and dispersion (unsigned), 16.16 seconds.
    let delay = i32::from_be_bytes(bytes[4..8].try_into().ok()?);
    let dispersion = u32::from_be_bytes(bytes[8..12].try_into().ok()?);
    let root = (u64::from(delay.unsigned_abs()).div_ceil(2) + u64::from(dispersion)) * 1_000_000;
    let uncertainty = rtt.div_ceil(2) + root.div_ceil(65_536) + 1000;
    if uncertainty > 300_000 {
        return None;
    }
    let measured_us = u64::midpoint(start, end);
    Some(UtcAnchor {
        unix_zero_us: u64::midpoint(received, sent).checked_sub(measured_us)?,
        measured_us,
        uncertainty_us: u32::try_from(uncertainty).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_timestamps_exclude_server_wait_and_check_origin_and_quality() {
        let mut request = [0; 48];
        request[40..].copy_from_slice(&[7; 8]);
        let mut reply = [0; 48];
        reply[0] = 0x24;
        reply[1] = 1;
        reply[24..32].copy_from_slice(&request[40..]);
        reply[32..36].copy_from_slice(&3_786_825_602_u32.to_be_bytes());
        reply[40..44].copy_from_slice(&3_786_825_602_u32.to_be_bytes());
        reply[44] = 32; // 125 ms spent on server
        let parse = |bytes: &[u8]| read(bytes, &request, 1_990_000, 2_135_000);
        assert_eq!(
            parse(&reply),
            Reply::Time(UtcAnchor {
                measured_us: 2_062_500,
                uncertainty_us: 11_000,
                unix_zero_us: 1_577_836_800_000_000,
            })
        );
        assert_eq!(parse(&reply[..47]), Reply::Missing);
        for (index, value) in [(0, 0xe4), (0, 0x23), (1, 16), (8, 3), (24, 0), (44, 128)] {
            let mut bad = reply;
            bad[index] = value;
            assert_eq!(parse(&bad), Reply::Missing);
        }
        reply[1] = 0;
        assert_eq!(parse(&reply), Reply::Stop);
        assert_eq!(unix_us(&[0, 0, 0, 1, 0, 0, 0, 0]), Some(2_085_978_497_000_000));
    }

    #[test]
    fn references_must_agree_and_resolve_off_the_local_network() {
        let a = UtcAnchor { unix_zero_us: 1_000_000, measured_us: 0, uncertainty_us: 10_000 };
        let b = UtcAnchor { unix_zero_us: 1_006_000, ..a };
        let combined = combine(a, b).expect("overlap");
        assert_eq!(combined.unix_zero_us, 1_003_000);
        assert_eq!(combined.uncertainty_us, 7000);
        assert!(combine(a, UtcAnchor { unix_zero_us: 1_025_000, ..b }).is_none());
        use std::net::{Ipv4Addr, Ipv6Addr};
        for ip in [
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            IpAddr::V6(Ipv4Addr::new(10, 0, 0, 4).to_ipv6_mapped()),
            IpAddr::from([192, 168, 1, 8]),
            IpAddr::from([100, 64, 1, 2]),
            IpAddr::from([0xfe80, 0, 0, 0, 0, 0, 0, 1]),
            IpAddr::from([0xff02, 0, 0, 0, 0, 0, 0, 1]),
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        ] {
            assert!(!public(ip));
        }
    }

    #[tokio::test]
    #[ignore = "queries public time from NIST and Cloudflare twice"]
    async fn live_utc_reference() {
        let clock = Clock::start();
        let mut reference = Reference::default();
        assert_eq!(reference.update(clock, false), None);
        assert!(reference.worker.is_none());
        assert_eq!(reference.update(clock, true), None);
        let (_, rx) = reference.worker.as_mut().expect("sampling");
        for round in 1..=2 {
            timeout(Duration::from_secs(38), rx.changed())
                .await
                .expect("deadline")
                .expect("reader");
            let sample = *rx.borrow_and_update();
            println!(
                "round {round}, checked uncertainty in us {:?}",
                sample.map(|s| s.uncertainty_us)
            );
        }
        let checked = reference.update(clock, true).expect("two corroborated rounds");
        assert!(checked.uncertainty_us <= 300_000);
        assert!(reference.update(clock, false).is_none());
        assert!(reference.worker.is_none());
    }
}
