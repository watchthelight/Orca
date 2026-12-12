<!-- <wtl> project: orca | file: ARCHITECTURE.md | author: watchthelight </wtl> -->
# ORCA architecture

Status: baseline from gate G0. It fixes the shape of the system and the rules that do not change.
The parts marked "decided in G1" are open until the G1 documents land under `docs/architecture/`.

## What ORCA is

Two people, each with their own music service and their own player, hear the same recording at the
same moment. ORCA does not play, carry or store audio. It carries what is playing, where the playhead
is, and the queue the two share. A session is a Pod. The person who creates it is the Pod host.

## Rules that do not change

1. The host's ORCA process owns the Pod: identity, admission, invitation validity, permissions,
   current track, playback timeline, queue and its revision, playback generation, event sequence,
   reference clock, lifecycle. The guest proposes, the host validates and commits.
2. No server owns any of that. A rendezvous or relay may help two instances find each other and may
   carry encrypted bytes. It never sees plaintext, never holds session state and is never the clock.
3. A Pod has at most two participants. The host enforces it.
4. No audio and no artwork cross between peers. Track identity, text and timing do
   (docs/decisions/0003-each-peer-renders-its-own-provider.md).
5. Players are driven through published interfaces only
   (docs/decisions/0002-published-interfaces-only.md).
6. Every message from the peer, every invitation parameter and every piece of provider metadata is
   untrusted input: bounded in size, validated, never interpreted as markup.
7. What the interface shows as measured was measured. What a provider cannot do is shown as
   unavailable.

## Parts

```
+--------------------------- ORCA process (one per person) ----------------------------+
|                                                                                      |
|  interface (Svelte 5, TypeScript)          apps/desktop/src, packages/design-system  |
|      |  commands and events over Tauri IPC                                           |
|  shell (Tauri 2): windows, tray, orca:// links, single instance   apps/desktop       |
|      |                                                                               |
|  engine: one actor per Pod, wires everything below                crates/engine      |
|      |                                                                               |
|      +-- session host (authoritative state machine, host only)    crates/session-host|
|      +-- session client (replica and pending intents, guest only) crates/session     |
|      +-- queue (ids, revisions, mutations; used by both roles)    crates/queue       |
|      +-- synchronization (clock estimate, timeline, drift control) crates/sync       |
|      +-- track resolver (canonical identity, matching, confidence) crates/resolver   |
|      +-- provider adapter for the local player                    crates/provider-*  |
|      +-- transport (find the peer, encrypted channel, framing)    crates/transport   |
|      +-- protocol (message types, versions, limits)               crates/protocol    |
|      +-- diagnostics (bounded series, redacted export)            crates/diagnostics |
|      +-- config and secrets (settings file, OS credential store)  crates/config      |
+--------------------------------------------------------------------------------------+
            |                                             |
     local player (Spotify or TIDAL desktop app)     the other ORCA instance
```

The engine crates do not depend on Tauri. Session host, session client, queue and synchronization
are written without I/O or clocks of their own: they take events and a timestamp and return new
state and actions. That is what makes them testable with simulated time, simulated networks and
simulated players, which the directive requires for G3 and for the sync tests.

| Directive component | Where it lives |
| --- | --- |
| Native desktop shell | `apps/desktop/src-tauri` |
| Visual interface | `apps/desktop/src`, `packages/design-system` |
| Embedded host server | `crates/session-host`, run inside the host's process by `crates/engine` |
| Peer transport | `crates/transport` |
| Session coordinator | `crates/engine` with `crates/session` |
| Synchronization engine | `crates/sync` |
| Provider adapters | `crates/provider-core`, `provider-winmedia`, `provider-spotify`, `provider-tidal`, `provider-sim` |
| Universal track resolver | `crates/resolver` |
| Shared queue engine | `crates/queue` |
| Local configuration | `crates/config` |
| Diagnostics | `crates/diagnostics` |
| Optional rendezvous and relay | decided in G1; nothing of ORCA's own is deployed without the owner's approval |

## Provider adapters

One trait, explicit capability flags, explicit connection states, as the directive lists them. Three
layers:

- `provider-core`: the trait, the capability flags (track observation, artwork, position, play,
  pause, seek, next, previous, track loading, search, queue observation, queue modification,
  playback event subscription), the discovery states (not installed, installed but not running,
  running, available for control, connected, actively playing, connected with limited capabilities,
  temporarily unavailable, error) and the catalog trait used by the resolver.
- `provider-winmedia`: what both players share on Windows. A GSMTC session wrapper with position
  extrapolation, a link opener that hands focus back, the Core Audio session for volume and mute, and
  detection of installed and running players.
- `provider-spotify`, `provider-tidal`: what differs. Link formats, the load procedure (one link on
  Spotify; link plus verified `next` presses on TIDAL), known quirks (TIDAL ignores a seek to 0 ms
  and publishes blank titles during a change; Spotify updates duration before title), and the client
  for the provider's official web API with sign-in through the authorization-code flow with PKCE.
- `provider-sim`: a deterministic player with configurable command latency, load time, position
  noise and failure injection. It is labelled as simulated everywhere it appears.

Measured behavior of the real players is in docs/research/provider-capabilities.md.

## State the host owns

```
Pod
  id, created_at, protocol version
  participants: host, guest (at most one), each with display name, avatar seed, provider, capabilities
  invitation: code, token, expires_at, attempts, revoked
  playback: generation, sequence, state (stopped | loading | playing | paused),
            track (canonical identity), position_ms at reference host time
  queue: revision, items (stable ids), repeat mode
  readiness per participant for the current generation
```

The expected playhead at host time `t` is `position_ms + (t - reference)` while playing and
`position_ms` otherwise. The guest converts host time to its own clock with the estimated offset.
Each instance compares the expected playhead with what its player reports and lets the drift
controller decide whether to correct.

## Open until G1

| Topic | What gets decided | Document |
| --- | --- | --- |
| Peer transport | library, direct and relayed paths, LAN, how the path type is reported | `docs/architecture/transport.md` |
| Rendezvous | how a six-character code finds the host without a server ORCA runs | `docs/architecture/invitations.md` |
| Wire format | framing, encoding, versioning, size limits | `docs/architecture/protocol.md` |
| Queue consistency | mutation set, ordering references, conflict rules, idempotency | `docs/architecture/queue.md` |
| Synchronization | clock filter, timeline invariants, controller states and defaults | `docs/architecture/synchronization.md` |
| Threat model | assets, attackers, mitigations, residual risk | `docs/architecture/threat-model.md` |

## Repository layout

```
apps/desktop/          Tauri shell and Svelte interface
crates/                Rust workspace (see the table above)
packages/design-system tokens, corner primitive, artwork environment
services/              optional self-hosted helpers; nothing here is deployed without approval
tests/                 cross-crate scenarios: two instances, simulated network, simulated players
scripts/               lint gate, probes against the real players, release helpers
assets/                brand, fonts with their licenses
docs/                  research, decisions, architecture, prompts, ledger
```
