// <wtl> project: orca | file: crates/transport/src/path.rs | author: watchthelight </wtl>
//! What kind of path carries the link, and how long a round trip takes.

use std::{net::IpAddr, time::Duration};

/// The four states the interface shows (`docs/architecture/transport.md`, "Path states").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PathKind {
    /// A UDP path to a public address.
    Direct,
    /// A UDP path to a private, link-local or loopback address.
    Local,
    /// The path goes through a relay.
    Relayed,
    /// No connection: never established, or lost.
    Unavailable,
}

/// The path in use right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathReport {
    /// Which kind of path carries data.
    pub kind: PathKind,
    /// The connection's own round-trip estimate for that path. `None` when there is no path.
    pub rtt: Option<Duration>,
}

impl PathReport {
    /// The report of a link that is not connected.
    pub const fn unavailable() -> Self {
        Self { kind: PathKind::Unavailable, rtt: None }
    }
}

/// Sorts the remote address of a UDP path into `Local` or `Direct`.
///
/// Private, link-local, unique-local and loopback addresses are `Local`. Everything else is
/// `Direct`, including the shared address space of carrier-grade NAT, because the path leaves
/// the local network there.
pub fn classify_ip(ip: IpAddr) -> PathKind {
    match ip {
        IpAddr::V4(v4) => {
            if v4.is_loopback() || v4.is_private() || v4.is_link_local() {
                PathKind::Local
            } else {
                PathKind::Direct
            }
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return classify_ip(IpAddr::V4(v4));
            }
            let first = v6.segments()[0];
            let unique_local = (first & 0xfe00) == 0xfc00;
            let link_local = (first & 0xffc0) == 0xfe80;
            if v6.is_loopback() || unique_local || link_local {
                PathKind::Local
            } else {
                PathKind::Direct
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::net::Ipv4Addr;

    fn kind(text: &str) -> PathKind {
        classify_ip(text.parse().expect("address"))
    }

    fn kind4(octets: [u8; 4]) -> PathKind {
        classify_ip(IpAddr::from(octets))
    }

    #[test]
    fn private_and_loopback_addresses_are_local() {
        for octets in [
            [127, 0, 0, 1],
            [10, 1, 2, 3],
            [172, 16, 0, 9],
            [172, 31, 255, 1],
            [192, 168, 1, 20],
            [169, 254, 10, 10],
        ] {
            assert_eq!(kind4(octets), PathKind::Local, "{octets:?}");
        }
        assert_eq!(kind("::1"), PathKind::Local);
        assert_eq!(kind("fe80::1"), PathKind::Local);
        assert_eq!(kind("fd12:3456::1"), PathKind::Local);
        let mapped = Ipv4Addr::new(192, 168, 0, 4).to_ipv6_mapped();
        assert_eq!(classify_ip(IpAddr::V6(mapped)), PathKind::Local);
    }

    #[test]
    fn public_addresses_are_direct() {
        for octets in [[198, 51, 100, 7], [203, 0, 113, 9], [172, 32, 0, 1]] {
            assert_eq!(kind4(octets), PathKind::Direct, "{octets:?}");
        }
        assert_eq!(kind("2001:db8::1"), PathKind::Direct);
        let mapped = Ipv4Addr::new(203, 0, 113, 9).to_ipv6_mapped();
        assert_eq!(classify_ip(IpAddr::V6(mapped)), PathKind::Direct);
    }
}
