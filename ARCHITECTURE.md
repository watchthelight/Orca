<!-- <wtl> project: orca | file: ARCHITECTURE.md | author: watchthelight </wtl> -->
# Orca architecture

The shape of the system and the rules that do not change. Which parts exist today is in
PROJECT_STATE.md. A walk through the code in plain words is in docs/HOW-IT-WORKS.md.

## What Orca is

Two people, each with their own music service and their own player, hear the same recording at the
same moment. Orca does not play, carry or store audio. It carries what is playing, where the playhead
is, and the queue the two share. A session is a Pod. The person who creates it is the Pod host.

## Rules that do not change

1. The host's Orca process owns the Pod: identity, admission, invitation validity, permissions,
   current track, playback timeline, queue and its revision, playback generation, event sequence,
   reference clock, lifecycle. The guest proposes, the host validates and commits.
2. No server owns any of that. A rendezvous or relay may help two instances find each other and may
   carry encrypted bytes. It never sees plaintext, never holds session state and is never the clock.
3. A Pod has at most two participants. The host enforces it.
4. No audio and no artwork cross between peers. Track identity, text and timing do
   (docs/decisions/0003-each-peer-renders-its-own-provider.md).
5. Players are driven through published interfaces
   (docs/decisions/0002-published-interfaces-only.md), with one exception: the player's own
   page is asked, through a debugging port on the loopback address, to load an exact track
   (docs/decisions/0007-attach-to-the-players.md), to look tracks up in the player's own
   catalog (docs/decisions/0009-the-players-own-catalogs.md), and to press its own play, pause,
   seek and volume controls (docs/decisions/0011-the-players-own-controls.md).
6. Every message from the peer, every invitation parameter and every piece of provider metadata is
   untrusted input: bounded in size, validated, never interpreted as markup.
7. What the interface shows as measured was measured. What a provider cannot do is shown as
   unavailable.

## Parts

```
+--------------------------- Orca process (one per person) --------------------------+
|                                                                                    |
|  interface (Svelte 5, TypeScript)                        apps/desktop/src          |
|      |  commands and events over Tauri IPC                                         |
|  shell (Tauri 2): windows, startup, player presence      apps/desktop/src-tauri    |
|      |                                                                             |
|  engine: the running Pod, joins everything below         crates/engine             |
|      |                                                                             |
|      +-- session: host and guest state machines          crates/session            |
|      +-- queue: one line with a mark, host edits         crates/queue              |
|      +-- sync: clock estimate, drift controller, tuning  crates/sync               |
|      +-- catalog: provider web APIs, matching, sign-in   crates/catalog            |
|      +-- players: media controls, links, simulated one   crates/players            |
|      +-- transport: encrypted link, invitations          crates/transport          |
|      +-- protocol: messages, framing, limits             crates/protocol           |
+------------------------------------------------------------------------------------+
            |                                             |
     local player (Spotify or TIDAL desktop app)     the other Orca instance
```

The crates do not depend on Tauri. Session, queue and sync are written without input, output or
clocks of their own: they take events and a timestamp and return new state and actions. That is
what lets them be tested with simulated time, simulated networks and simulated players. What each
crate offers the others is fixed in docs/architecture/engine.md.

One Orca process runs per person and computer. A second start hands its arguments to the first
and ends. The Pod lives in the shell, so it goes on while the window is minimized or in the tray,
and the window's page is told when nobody can see it. The tray menu is drawn from the same view
as the screens and sends play, pause and resync to the engine without the page. The compact
player is the same window and page at 360 by 160: the shell changes the window on one command
and puts it back as it was. An `orca://`
link from outside arrives as an argument, passes the invitation grammar of `crates/protocol` or
is dropped, and fills the code field. It starts nothing by itself.

| Directive component | Where it lives |
| --- | --- |
| Native desktop shell | `apps/desktop/src-tauri` |
| Visual interface | `apps/desktop/src` |
| Embedded host server | the host side of `crates/session`, run inside the host's process by `crates/engine` |
| Peer transport | `crates/transport` |
| Session coordinator | `crates/engine` with `crates/session` |
| Synchronization engine | `crates/sync` |
| Provider adapters | `crates/players` for the local player, `crates/catalog` for the provider's web API |
| Universal track resolver | `crates/catalog` (matching and the resolver) |
| Shared queue engine | `crates/queue` |
| Local configuration and diagnostics | `crates/engine` |
| Optional rendezvous and relay | nothing of Orca's own: the iroh project's public relays and lookup service (decisions 0005 and 0006) |

## Provider adapters

A player is whatever implements the `Player` trait in `crates/players`: observe, load a track and
hold it paused, play, pause, seek, volume. Capabilities are explicit flags and presence is one of a
fixed list of states (not installed, installed, running, available, playing, error).

- The Windows adapter serves both services. It reads and steers the player through the system
  media controls, opens tracks through the player's registered link scheme and hands window focus
  back, and uses the Core Audio session for volume and for silence while a track is cued. A player
  Orca started with its debugging port also loads, searches, plays, pauses, seeks and sets its
  volume through its own page, and the routes above stand behind it.
- What differs per service is small: the link format and the load procedure (one link on Spotify;
  a link plus verified `next` presses on TIDAL) and the known quirks (TIDAL ignores a seek to 0 ms
  and publishes blank titles during a change; Spotify updates duration before title).
- The simulated player has configurable command latency, load time, position noise and failures.
  It is labelled as simulated everywhere it appears.

The provider's web API is a separate concern in `crates/catalog`: search, lookup by ISRC and by
id, and sign-in through the authorization-code flow with PKCE.

Measured behavior of the real players is in docs/research/provider-capabilities.md.

## State the host owns

```
Pod
  id, creation time, protocol version
  participants: host, guest (at most one), each with display name, avatar, provider, capabilities
  invitations: open code and link secrets, their age, failed attempts
  playback: generation, state (idle | preparing | playing | paused),
            current item, position_ms at a host time
  queue: revision, history, current, upcoming (stable ids), repeat mode
  readiness per participant for the current generation
  permissions, event sequence
```

The expected playhead at host time `t` is `position_ms + (t - reference)` while playing and
`position_ms` otherwise. The guest converts host time to its own clock with the estimated offset.
Each instance compares the expected playhead with what its player reports and lets the drift
controller decide whether to correct.

## Design documents

| Topic | Document |
| --- | --- |
| Peer transport: library, direct and relayed paths, how the path type is reported | `docs/architecture/transport.md` |
| Invitations: codes, links, proofs, admission rules | `docs/architecture/invitations.md` |
| Wire format: messages, framing, versioning, size limits | `docs/architecture/protocol.md` |
| Queue: edits, ordering, conflicts, replay | `docs/architecture/queue.md` |
| Contracts between the crates | `docs/architecture/engine.md` |
| Synchronization: the timeline, the guest's clock, starts, corrections, what a simulation and two live Pods showed | `docs/architecture/synchronization.md` |
| Threat model: what is worth protecting, who could attack, the measured network surface, every destination, what is left open | `docs/architecture/threat-model.md` |

## Repository layout

```
apps/desktop/     Tauri shell (src-tauri) and Svelte interface (src)
crates/           the Rust workspace
spikes/link/      the transport experiment that decisions 0005 and 0006 rest on
scripts/          lint gate, probes against the real players, design helpers, the end-to-end script
docs/             research, decisions, architecture, prompts, evidence, ledger
```
