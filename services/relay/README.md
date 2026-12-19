<!-- <wtl> project: orca | file: services/relay/README.md | author: watchthelight </wtl> -->
# Regional Pod relay

The client and service use iroh 1.7.0. A regional service brings two endpoint
keys together over secure WebSockets on TCP 443. QUIC address discovery on
UDP 7842 helps the peers find a direct route. If UDP fails, the WebSocket
continues carrying encrypted packets. Each relay needs a stable name pointing
to one instance. Do not put independent servers behind a round-robin name.
Peers that reach different instances cannot find one another.

The default build uses the public relay map. No regional service is active
until its region is included in a client build and a server is running.
No change to the Friends service, invitation format or player accounts.

## Reproduce the outage tests

Build the pinned server separately. The desktop never depends on the server
features or the test certificates. Use a checkout with the Rust toolchain,
Python 3.11 or later and OpenSSL 3. On Windows the script also looks in Git
for Windows. Clear the CC environment override if it points at cl.exe.

```
cargo install iroh-relay --version 1.7.0 --locked --features server --debug --root target/relay-tools
python services/relay/check.py target/relay-tools/bin/iroh-relay.exe
```

On Linux omit the .exe suffix. The script builds an ephemeral CA and leaf
certificate, restricts both service configurations to loopback and hands the
test process the CA. No OS trust settings change. Tests start the real servers
and stop only their own child processes. Test trust is compiled out of the app.

- With direct paths disabled, kill the advertised server. Wait for the guest
  to observe the failure, reconnect with the same endpoint key, send the seat
  message and check a control frame on the surviving relay.
- With direct paths enabled, wait for a direct connection, stop both relays,
  send a frame, close the connection and reconnect without either relay.

## Operating a region

The included systemd unit and template are for an approved deployment.
No installation, DNS or certificate automation runs from this directory.

1. Build `iroh-relay` with the same locked install command without `--debug`.
   Use a dedicated unprivileged account named `orca-relay`. Install the binary
   at `/usr/local/bin/iroh-relay` and the unit in `/etc/systemd/system/`.
2. Configure `/etc/orca-relay/relay.toml` from the template. Replace the
   sample region in `relay_urls` with the real region. Supply a publicly
   trusted certificate chain and restricted private key at the configured
   paths. Manual certificates require a restart after renewal. Rotate
   regions separately. The sample binds IPv4 only.
3. Expose TCP 443 and UDP 7842 on the dedicated server. Keep HTTP and
   metrics bound to loopback. Monitor TLS expiry, available file descriptors,
   connections and traffic costs. The v3 handshake authenticates endpoint
   keys. The template accepts any compatible client and caps inbound bytes
   per client. It has no account authorization or global egress cap.
   Version 1.7.0 does not enforce its connection rate settings. Set a
   connection limit at the network edge and an egress budget before
   enabling access. Never include a shared relay password in a build.
4. Verify the HTTPS ping, a complete invitation through the service with
   UDP disabled, and a direct transfer between separate networks. An HTTP
   ping alone cannot prove the WebSocket and QUIC exchange works.
5. For a trial build, set the build environment variable or GitHub repository
   variable `ORCA_RELAY_REGIONS` to the deployed labels, for example
   `use1,euc1`. Only lowercase letters and digits are accepted, up to
   sixteen per label, at most two distinct labels. The client adds
   `https://<region>.relay.watchthelight.org/` to its approved relays.
   Invalid lists fail configuration. Never enable a region before it is live.
6. Verify joins, code entry, seat recovery and host transfer in both directions.
   Removing the labels from a subsequent build returns it to public relays.
   Retain service for older clients during the transition.

The operator can see network addresses, endpoint keys, traffic sizes and timing.
The relay holds no invitation secrets, decrypted protocol messages or playback
authority. Keep request logs off and metrics private.
