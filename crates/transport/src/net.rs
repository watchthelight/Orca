// <wtl> project: orca | file: crates/transport/src/net.rs | author: watchthelight </wtl>
//! Binding endpoints, and the few facts read from a connection.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, SecretKey, Watcher,
    address_lookup::{DnsAddressLookup, PkarrPublisher, PkarrResolver},
    endpoint::{
        Connection, IdleTimeout, Incoming, NetReportConfig, QuicTransportConfig, VarInt, presets,
    },
};
use n0_future::{FuturesUnordered, StreamExt, join_all};

use crate::{
    IDLE_TIMEOUT, KEEP_ALIVE,
    config::{Config, RelayAllow, canonical},
    error::{DialError, TransportError},
    lookup::AllowListed,
};

/// What one endpoint is for.
struct Spec<'a> {
    pub config: &'a Config,
    pub allow: &'a RelayAllow,
    pub secret: SecretKey,
    /// The ALPN this endpoint accepts. `None` for an endpoint that only dials.
    pub alpn: Option<&'static [u8]>,
    /// Whether the endpoint publishes its home relay to the lookup service.
    pub publish: bool,
}

/// iroh keeps one home relay per endpoint. Each public route therefore
/// needs its own socket, all with the same per-Pod or per-guest identity.
/// A single socket handles private maps, disabled relays and inconclusive checks.
#[derive(Clone)]
pub(crate) struct Routes(Vec<(Option<RelayUrl>, Endpoint)>);

impl Routes {
    pub(crate) async fn bind(
        config: &Config,
        allow: &RelayAllow,
        secret: SecretKey,
        alpn: Option<&'static [u8]>,
    ) -> Result<Self, TransportError> {
        let mut routes = Vec::new();
        for relay in allow.routes() {
            let pinned = relay.as_ref().map(|url| allow.pinned(url));
            let result = bind(Spec {
                config,
                allow: pinned.as_ref().unwrap_or(allow),
                secret: secret.clone(),
                alpn,
                // Only one publisher may write the lookup record for a key.
                publish: alpn.is_some() && routes.is_empty(),
            })
            .await;
            match result {
                Ok(endpoint) => routes.push((relay, endpoint)),
                Err(e) if routes.is_empty() => return Err(e),
                Err(_) => {}
            }
        }
        Ok(Self(routes))
    }

    pub(crate) fn id(&self) -> EndpointId {
        self.0[0].1.id()
    }

    pub(crate) fn direct_addrs(&self) -> Vec<SocketAddr> {
        loopback_addrs(&self.0[0].1)
    }

    pub(crate) fn relay(&self) -> Option<String> {
        self.0.iter().find_map(|(_, endpoint)| {
            endpoint
                .home_relay_status()
                .get()
                .iter()
                .find(|s| s.is_connected())
                .map(|s| s.url().to_string())
        })
    }

    pub(crate) async fn online(&self) {
        let mut pending: FuturesUnordered<_> = self.0.iter().map(|(_, ep)| ep.online()).collect();
        pending.next().await;
    }

    pub(crate) async fn accept(&self) -> Option<Incoming> {
        let mut pending: FuturesUnordered<_> = self.0.iter().map(|(_, ep)| ep.accept()).collect();
        while let Some(incoming) = pending.next().await {
            if incoming.is_some() {
                return incoming;
            }
        }
        None
    }

    pub(crate) async fn close(&self) {
        join_all(self.0.iter().map(|(_, ep)| ep.close())).await;
    }

    /// Give the advertised relay a head start. If it failed HTTPS or was
    /// absent, start with the fastest responding local relay. Only a completed
    /// TLS connection wins, before any invitation proof is written.
    pub(crate) async fn connect(
        &self,
        addr: EndpointAddr,
        alpn: &'static [u8],
    ) -> Result<Connection, DialError> {
        let hint = addr.relay_urls().next().map(canonical);
        let mut routes: Vec<_> = self.0.iter().collect();
        routes.sort_by_key(|(url, _)| url.as_ref().map(canonical) != hint);
        let missed_hint = hint.is_some()
            && routes.iter().all(|(url, _)| url.is_some() && url.as_ref().map(canonical) != hint);
        let mut pending = FuturesUnordered::new();
        for (index, (url, endpoint)) in routes.into_iter().enumerate() {
            let target = match url {
                None => addr.clone(),
                Some(url) => addr.ip_addrs().copied().fold(
                    EndpointAddr::new(addr.id).with_relay_url(url.clone()),
                    EndpointAddr::with_ip_addr,
                ),
            };
            pending.push(async move {
                if index > 0 {
                    tokio::time::sleep(Duration::from_millis(1500 * index as u64)).await;
                }
                endpoint.connect(target, alpn).await
            });
        }
        let mut error = DialError::Timeout;
        while let Some(result) = pending.next().await {
            match result {
                Ok(connection) => return Ok(connection),
                Err(e) => error = DialError::Unreachable(e.to_string()),
            }
        }
        Err(if missed_hint { DialError::NoSharedRelay } else { error })
    }
}

/// The QUIC settings of every link: keep-alive 2 s, idle timeout 12 s, one stream the peer may
/// open (the control stream), no unidirectional streams.
fn transport_config() -> Result<QuicTransportConfig, TransportError> {
    let idle = IdleTimeout::try_from(IDLE_TIMEOUT)
        .map_err(|_| TransportError::Config("idle timeout out of range".into()))?;
    Ok(QuicTransportConfig::builder()
        .keep_alive_interval(KEEP_ALIVE)
        .default_path_keep_alive_interval(KEEP_ALIVE)
        .max_idle_timeout(Some(idle))
        .default_path_max_idle_timeout(IDLE_TIMEOUT)
        .max_concurrent_bidi_streams(VarInt::from_u32(1))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .build())
}

/// How an endpoint looks at its network. The https probes stay: on a network that blocks UDP
/// they are the only way to pick a relay. The check for a captive portal goes. It is a request
/// to a relay over plain http, the only thing an endpoint would send unencrypted, and its
/// answer would only change how often the relays are asked again.
fn report_config() -> NetReportConfig {
    let mut config = NetReportConfig::default();
    config.captive_portal_check = false;
    config
}

/// Binds an endpoint. iroh is built without its port mapper (see the root manifest), so nothing
/// here asks a router for anything.
async fn bind(spec: Spec<'_>) -> Result<Endpoint, TransportError> {
    if spec.config.relay_only && spec.allow.is_disabled() {
        return Err(TransportError::Config("relay_only needs relays".into()));
    }
    let mut builder = Endpoint::builder(presets::Minimal)
        .secret_key(spec.secret)
        .transport_config(transport_config()?)
        .net_report_config(report_config());
    if let Some(alpn) = spec.alpn {
        builder = builder.alpns(vec![alpn.to_vec()]);
    }
    if spec.allow.is_disabled() {
        builder = builder.relay_mode(RelayMode::Disabled);
    } else {
        builder = builder
            .relay_mode(spec.allow.mode())
            .address_lookup(AllowListed::new(PkarrResolver::n0_dns(), spec.allow.clone()))
            .address_lookup(AllowListed::new(DnsAddressLookup::n0_dns(), spec.allow.clone()));
        if spec.publish {
            // Publishes the home relay only. The default filter keeps IP addresses out.
            builder = builder.address_lookup(PkarrPublisher::n0_dns());
        }
    }
    if spec.config.relay_only {
        builder = builder.clear_ip_transports();
    }
    builder.bind().await.map_err(|e| TransportError::Bind(e.to_string()))
}

/// 32 bytes from the TLS exporter of this connection under a protocol label.
pub(crate) fn exported(conn: &Connection, label: &[u8]) -> Result<[u8; 32], String> {
    let mut out = [0u8; 32];
    conn.export_keying_material(&mut out, label, b"")
        .map_err(|e| format!("TLS exporter: {e:?}"))?;
    Ok(out)
}

pub(crate) fn key_bytes(id: &EndpointId) -> [u8; 32] {
    *id.as_bytes()
}

pub(crate) fn endpoint_id(key: &[u8; 32]) -> Result<EndpointId, String> {
    EndpointId::from_bytes(key).map_err(|_| "not a valid endpoint key".to_owned())
}

/// Whole seconds since 1970 on this machine's wall clock.
pub(crate) fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The sockets an endpoint is bound to, with unspecified addresses turned into loopback, so a
/// peer on the same machine can use them. For tests and diagnostics.
pub(crate) fn loopback_addrs(endpoint: &Endpoint) -> Vec<SocketAddr> {
    endpoint
        .bound_sockets()
        .into_iter()
        .map(|mut addr| {
            if addr.ip().is_unspecified() {
                addr.set_ip(match addr.ip() {
                    IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::LOCALHOST),
                    IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::LOCALHOST),
                });
            }
            addr
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Relays;
    use orca_protocol::ALPN_POD;
    use tokio::time::timeout;

    /// Model two different HTTPS results. Both peers have a different first
    /// choice. Only their second relay is shared. Neither peer has UDP.
    #[tokio::test]
    #[ignore = "needs outbound internet: public relays"]
    async fn different_first_choices_connect_over_the_shared_backup() {
        let config = Config { relay_only: true, ..Config::default() };
        let mut host = RelayAllow::checked(&Relays::Public).await.expect("public map");
        let common = host.routes().flatten().next().expect("one reachable relay");
        let all = host.allowed();
        let mut others = all.iter().filter(|url| **url != common);
        let advertised = others.next().expect("host preference").clone();
        let mut guest = host.clone();
        host.prefer_online(&[advertised.clone(), common.clone()]);
        guest.prefer_online(&[others.next().expect("guest preference").clone(), common]);
        let host = Routes::bind(&config, &host, SecretKey::generate(), Some(ALPN_POD))
            .await
            .expect("host");
        let guest =
            Routes::bind(&config, &guest, SecretKey::generate(), None).await.expect("guest");
        assert_eq!((host.0.len(), guest.0.len()), (2, 2));
        let addr = EndpointAddr::new(host.id()).with_relay_url(advertised);
        timeout(Duration::from_secs(25), async {
            host.0[1].1.online().await;
            let accept = async { host.accept().await.expect("incoming").await.expect("accept") };
            let (client, server) = tokio::join!(guest.connect(addr, ALPN_POD), accept);
            let client = client.expect("shared relay");
            assert_eq!(client.remote_id(), host.id());
            assert_eq!(server.remote_id(), guest.id());
            client.send_datagram(bytes::Bytes::from_static(b"test")).expect("send");
            assert_eq!(&server.read_datagram().await.expect("receive")[..], b"test");
        })
        .await
        .expect("shared route in time");
        tokio::join!(guest.close(), host.close());
    }
}
