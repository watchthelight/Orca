<!-- <wtl> project: orca | file: docs/architecture/transport.md | author: watchthelight </wtl> -->
# Peer transport

How two Orca instances reach each other and what the link gives the layers above it. The choice
and its alternatives are in [decision 0005](../decisions/0005-peer-transport.md). Measurements are
in [spikes/link](../../spikes/link/README.md).

## What the link provides

| Property | How |
| --- | --- |
| Identity | Each endpoint is an Ed25519 key pair. The Pod endpoint's key is random per Pod. |
| Authentication of the host | The guest dials a public key taken from the invitation. TLS 1.3 completes only with the holder of that key. |
| Authentication of the guest | Not by the link. The guest proves an invitation secret right after connecting ([invitations.md](invitations.md)). On reconnect, the guest is recognized by the key it was admitted with. |
| Confidentiality and integrity | QUIC with TLS 1.3 between the two endpoints. A relay forwards ciphertext. |
| Reliable ordered delivery | One bidirectional QUIC stream, the control stream. |
| Unreliable timely delivery | QUIC datagrams, at most 1200 bytes each (the spike saw a limit of 1288). |
| Path information | Which path carries data now, and its round-trip time, read from the connection. |

## Establishing a connection

1. The host binds its Pod endpoint when the listener presses `Create a Pod`, before any
   invitation exists, and waits up to 8 s for a relay connection (`HOST_RELAY_WAIT`). On a cold
   start that took 3.1 s in the spike. Nothing is bound earlier: at the home screen the program
   holds no socket at all, and the endpoint is closed again when the Pod ends (measured,
   [docs/evidence/network](../evidence/network/README.md)). From the press to the code on the
   screen took 6.7 to 7.3 s in the end-to-end runs (step 2 in
   [docs/evidence/e2e](../evidence/e2e/README.md)), which includes the doorbell coming online.
2. Both ends check the configured public relays over HTTPS. Each side binds one iroh endpoint
   per responding relay under its own fresh key. The host does this for the Pod and separately
   for the code's doorbell. Only the first public iroh endpoint per key publishes a lookup
   record. A pinned route dials its own relay without consulting public address resolvers.
   Private relay lists and inconclusive checks keep iroh's usual single endpoint and discovery.
3. The guest dials the host's key. A reachable relay named in a ticket gets first try. Otherwise
   the guest starts with the first relay to answer its own check. It starts another attempt every
   350 ms while waiting (`net::attempt`). Only the first authenticated connection carries the
   proof. Host admission, invitation limits and seats are shared across all routes.
4. The first packets travel through the relay. Both sides then try direct UDP paths (their local
   addresses, and the public addresses the relay observed) and move to the best one that works.
   In the spike this took 152 to 175 ms. If none works, the link stays on the relay.
5. The guest opens the control stream and starts the handshake in [protocol.md](protocol.md).

No step asks the user for anything, and none changes a router or a firewall. Outbound UDP and
outbound HTTPS are all that is needed. On networks that block UDP entirely, the relay path over
HTTPS still works.

## Path states

The interface shows one of four states. They are computed, never assumed.

| State | Condition |
| --- | --- |
| `direct` | The selected path is a UDP path to a public address. |
| `local network` | The selected path is a UDP path to a private, link-local or loopback address. |
| `relayed` | The selected path goes through a relay. |
| `unavailable` | There is no connection: never established, or lost and being retried. |

The telemetry strip shortens these to `P2P`, `LAN`, `RELAY` and `OFFLINE`. A change of path is
logged with a timestamp for the inspector's recovery history, and triggers a burst of clock
samples, because the delay has just changed.

## Liveness and loss of the link

| Setting | Value | Reason |
| --- | --- | --- |
| QUIC keep-alive | 2 s | Keeps NAT mappings open and makes a dead path visible quickly |
| QUIC idle timeout | 12 s | After this the connection is declared lost |
| "Unstable" hint | 3 timing packets in a row unanswered | Shown as stale telemetry before the connection is given up |
| Redial backoff | 0.5, 1, 2, 4, then every 5 s | Until the grace period ends |
| Grace period | 120 s, a host setting | How long a seat is kept for a peer that dropped |

These are starting values. They are confirmed or changed by the fault-injection tests in G3 and
G6, and the measured outcome replaces this sentence.

When the link is lost:

- The guest keeps the last snapshot, shows `reconnecting`, keeps its player running on the last
  known timeline, and redials with the same endpoint key.
- The host keeps the guest's seat for the grace period. A connection from the admitted key is let
  back in without an invitation and receives a fresh snapshot.
- When the grace period ends with no return, the host frees the seat and can invite again. The
  guest shows that the Pod is out of reach and offers to keep listening alone.

If the host changes networks, iroh reconnects the existing endpoints. When none of their relays
is connected, the Pod and doorbell listeners recheck public relays that missed the initial HTTPS
check. The guest rechecks on redial. Each endpoint group waits at least one idle timeout between
checks. A recovered relay gets a socket with the same identity so the invitation and seat stay
valid. It leaves established connections and the original lookup publisher alone.

A guest remembers one selected direct socket address in memory for the current host key for
up to 120 seconds. Redial races that path and live relays against new HTTPS checks. Relay-only
connections never cache a direct address. After two keep-alive intervals without inbound packets
on a disconnected relay, the guest can close the stalled link early if another relay is online.
A selected direct path, returning traffic or a recovered relay cancels this early switch.

## What the public services see

| Service | Sees | Does not see |
| --- | --- | --- |
| Relay | Both endpoint keys of a connection, both public IP addresses, packet sizes and timing | Any message content, who the people are, what is playing |
| Lookup service | An endpoint key and the relay it uses; the IP address of whoever publishes or asks | Direct addresses (Orca publishes the relay only), any message content |

The defaults are run by the iroh project. An operator can add up to two independent relay regions
at build time ([service and tests](../../services/relay/README.md)). They use the same encrypted
transport with secure WebSockets on TCP 443 and optional QUIC address discovery on UDP 7842.
Each peer must be able to reach a shared relay for the first connection. A relay deployment
requires separate approval. The transport also accepts explicit lists for tests and diagnostics.

## Which servers Orca contacts

Orca dials only the relays on its configured list and the configured lookup service. A relay
address that arrives from outside, in a ticket or in a lookup answer, is used only when it is on
that list. Otherwise it is dropped, and the transport crate tells its caller so. The app does not
show that anywhere yet. Builds can have different regional lists. An invitation cannot add
a relay to either list.

The transport library would also send one thing in clear text, and Orca turns that off. To find
out whether the login page of a hotel or a cafe sits in the way, the library asks a relay over
plain http. Before the change the socket probe saw both copies of a Pod try port 80 of three
relays. Orca's endpoints are now built without that check (`report_config` in
`crates/transport/src/net.rs`), and the record of a whole Pod shows port 443 and UDP only
([docs/evidence/network](../evidence/network/README.md)).

Direct paths are different by nature. Finding one means sending UDP packets to the addresses the
other peer reports for itself, and there is no list those could be checked against. The
[threat model](threat-model.md) covers what that exposes.

## Interface to the rest of Orca

`crates/transport` exposes a small interface and hides iroh behind it:

- `Link`: send and receive frames on the control stream, send and receive datagrams, read the
  path report, wait for closure.
- `Listener`: accept links on the Pod endpoint, with the remote key attached.
- `MemoryLink`: the same interface in memory, with scripted one-way delay per direction, jitter,
  loss, reordering of datagrams and scheduled outages, driven by a virtual clock. Every protocol,
  queue and synchronization test above the transport runs on this.

## Not done, and why

- **Port mapping.** Compiled out. It changes router state without consent.
- **Discovery by local broadcast.** Two machines on one network already get a `local network`
  path through the normal procedure, and both need the internet for their music anyway.
- **Host migration.** If the host goes, the Pod ends. The directive rules migration out for the
  first version unless consistency can be kept, and a second authority is exactly what the design
  avoids.

## Status

| Item | Status |
| --- | --- |
| Link between two processes on one machine, direct | Passed live (spike, `live_relay`, and two app windows in docs/evidence/e2e) |
| Link forced through the public relay | Passed live (spike) |
| Link between two homes behind different routers | Not tested |
| Behavior on a network that blocks UDP | Not tested |
| Behavior on carrier-grade or symmetric NAT | Not tested |
| Recovery after a network change | Not tested |
| Relay allow-list for tickets and lookup answers | Passed live over iroh on loopback (`cargo test -p orca-transport --test iroh_loopback`) |
| A link that drops and comes back, in the app | Not tested. In simulation the session picks up 44 ms after the new connection (docs/architecture/synchronization.md) |
