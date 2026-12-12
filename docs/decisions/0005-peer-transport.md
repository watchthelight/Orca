<!-- <wtl> project: orca | file: docs/decisions/0005-peer-transport.md | author: watchthelight </wtl> -->
# 0005: the peer link is QUIC through iroh, with port mapping compiled out

- Status: accepted
- Date: 2026-12-11
- Gate: G1
- Issue: #11

## Context

The host's Orca instance is the server of its Pod. The guest has to reach it from another home,
usually through two consumer routers, with nobody forwarding a port. The directive asks for a
direct connection where one is possible, an encrypted relay where it is not, a visible difference
between the two, and no Orca service that could become the authority over a session. It also says:
"Do not automatically modify router or firewall configuration without understandable consent."

What the link has to carry is small: a few hundred bytes a second of session messages that must
arrive in order, and timing packets that are better lost than late.

Options looked at:

| Option | What it would take | Why not, or why |
| --- | --- | --- |
| WebSocket to a central relay | A server that every message passes through | That server becomes the session's single point of failure and needs hosting approval before anything works |
| WebRTC data channels | A signaling service, STUN and TURN servers, a large native stack | Needs Orca-run signaling before two peers can talk at all; nothing in it finds a peer by key |
| Plain QUIC with hand-written hole punching | Own rendezvous, own NAT probing, own relay protocol | Rebuilds what exists, with the usual years of edge cases |
| libp2p | Its relay and hole punching protocols plus a peer routing layer | Much larger surface than two peers need; public relays are not a given |
| iroh | One crate | Chosen, see below |

[iroh](https://github.com/n0-computer/iroh) (1.7.0, dual licensed MIT or Apache-2.0) gives an
endpoint identified by an Ed25519 public key. Connections are QUIC with TLS 1.3, where each side's
certificate is its raw public key, so both ends are authenticated to their keys and the traffic is
encrypted end to end. A connection starts through a relay (an HTTPS server that forwards
encrypted packets by key) and moves to a direct UDP path when hole punching succeeds. The project
runs public relays and a public lookup service that maps a key to the relay its owner sits on.

The spike in `spikes/link` measured it on the development machine
([results](../../spikes/link/README.md)): connected over the relay in 61 ms, direct path selected
152 to 175 ms after dialing, relay-only round trip 51 to 86 ms with 99 of 100 timing packets
answered, path type readable from the connection at any moment.

## Decision

1. The peer link is an iroh connection. One connection per guest, ALPN `orca/pod/1`.
2. Every Pod gets a fresh random endpoint key. The key is the Pod's network identity and is never
   reused, so nothing links one Pod to the next.
3. iroh is built with `default-features = false`. Its default feature set includes a port mapper
   that asks the router for a forwarding rule over UPnP, NAT-PMP or PCP. Orca does not ship that
   code. If it is ever wanted, it becomes a setting that is off until the user turns it on, behind
   a prompt that says what it does to the router.
4. The relay and the lookup service are settings, with the iroh project's public ones as defaults.
   Pointing them at a server of the owner's is a configuration change, not a code change. Running
   such a server needs the owner's approval first.
5. The path in use is reported from the connection itself: `direct`, `relayed`, `local network`
   (the selected path's remote address is private or link-local) or `unavailable`.
6. Session messages go over one reliable stream. Timing packets go as QUIC datagrams, with a
   second stream as the fallback when a path offers no datagrams.
7. Nothing in the engine crates depends on iroh types. `crates/transport` wraps it behind Orca's
   own link interface, and an in-memory link with scripted delay, jitter and loss implements the
   same interface for tests.

## Consequences

- Orca depends on two public services it does not control, for reaching a peer: the relays and
  the lookup service. They carry no session state and see no plaintext, but if both are down, two
  homes cannot connect. That is recorded as a known limitation and is the reason both are
  configurable.
- The relay operator can see the two endpoint keys of a Pod, both public IP addresses and the
  size and timing of the encrypted packets. The lookup service sees an endpoint key and the relay
  it uses, not its IP addresses in the record. Both are in the threat model.
- Without the port mapper, some double-NAT setups that a forwarding rule would have opened will
  stay on the relay. The interface says so (`RELAY`) and the timing numbers show what it costs.
- Choosing a home relay takes about 3 s on a cold start (measured). The endpoint for the next Pod
  is therefore bound ahead of time, as soon as the app is idle on the home screen.
- A link between two different homes has not been measured yet. Status: Not tested. The spike has
  `host` and `join` modes for that test and the result goes into the ledger when it is run.
- iroh brings a deep dependency tree: 243 packages are compiled for Windows (`cargo tree -p iroh
  --prefix none --edges normal,build`, unique lines), and the lock file holds 366 for all
  platforms. The lock file pins every one of them. A `cargo deny` job that checks their licenses
  and advisories is part of the CI work of this gate, and until it runs that check is Not tested.

## Later notes

- 2026-12-12: the endpoint is not bound ahead of time after all. The app binds it when the
  listener presses Create or Join and holds no socket at the home screen, which was measured
  ([docs/evidence/network](../evidence/network/README.md)). From the press to the code on the
  screen took 6.7 to 7.3 s in the end-to-end runs.
- 2026-12-12: of the two services only the relays can be replaced in the transport crate, and
  the app has no setting for either. Whether to keep relying on the iroh project's servers is
  issue #22.
- 2026-12-12: the `cargo deny` job does not exist yet. It is issue #23.
