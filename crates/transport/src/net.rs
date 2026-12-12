// <wtl> project: orca | file: crates/transport/src/net.rs | author: watchthelight </wtl>
//! Binding endpoints, and the few facts read from a connection.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::{SystemTime, UNIX_EPOCH},
};

use iroh::{
    Endpoint, EndpointId, RelayMode, SecretKey,
    address_lookup::{DnsAddressLookup, PkarrPublisher, PkarrResolver},
    endpoint::{Connection, IdleTimeout, NetReportConfig, QuicTransportConfig, VarInt, presets},
};

use crate::{
    IDLE_TIMEOUT, KEEP_ALIVE,
    config::{Config, RelayAllow},
    error::TransportError,
    lookup::AllowListed,
};

/// What one endpoint is for.
pub(crate) struct Spec<'a> {
    pub config: &'a Config,
    pub allow: &'a RelayAllow,
    pub secret: SecretKey,
    /// The ALPN this endpoint accepts. `None` for an endpoint that only dials.
    pub alpn: Option<&'static [u8]>,
    /// Whether the endpoint publishes its home relay to the lookup service.
    pub publish: bool,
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
pub(crate) async fn bind(spec: Spec<'_>) -> Result<Endpoint, TransportError> {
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
