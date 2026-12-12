<!-- <wtl> project: orca | file: docs/HOW-IT-WORKS.md | author: watchthelight </wtl> -->
# How Orca works

Written for someone who has to explain the code to somebody else. No Rust needed.

## The idea

Two people, two music players. Orca never plays music. It presses the buttons of the player you
already have (load this track, play, pause, seek), reads where the player is, and tells the other
person's Orca what should be playing and where. The copy of whoever created the Pod is the host,
and the host has the last word on everything.

## What happens in a Pod

This is the design. The section "What is missing" says which part of it is not written yet.

### The two copies find each other

The host's Orca makes a fresh key pair for this Pod and waits
for a connection (`crates/transport`). It hands out a link or a six-character code. A link holds
the host's public key and a 128-bit secret. A code is too short to be a secret, so it works
differently: both sides run the code through a deliberately slow hash and get the same key pair,
the "doorbell". The guest rings the doorbell, proves it knows the code, and gets a pass that is
good once and for a minute. Three wrong tries and the code is dead. With a code the host is also
asked to say yes, and both screens show the same four digits so the two can check on the phone
that the waiting guest is the friend.

The connection is QUIC, made with the iroh library. It is encrypted from one Orca to the other. It
goes straight between the two computers when their routers allow it and through a public relay
when they do not. The relay can tell that two addresses are talking, but not what they say.

### They agree on time

Two computers never have the same clock. The guest asks the host for the
time again and again (`crates/sync/src/clock.rs`) and trusts the answers that came back fastest,
because a fast round trip leaves the least room for error. Everything about playback is then said
in host time.

### One queue

The host owns the queue (`crates/queue`). When either person adds, moves or removes
a track, the request goes to the host. The host applies it and sends out what changed, and the
guest replays that on its copy. Every change carries a counter and a checksum of the order, so a
guest that missed something notices and asks for the whole queue again.

### The same track on two services

A Spotify id means nothing to TIDAL. A track travels as its
ISRC (the code a recording gets from its label) with title, artist and length, and each side looks
it up in its own service (`crates/catalog`). A live version or a remaster is a different
recording. It is offered as an alternative and never swapped in quietly.

### The same moment

The host announces: this track, from this position, at this host time. Each
side loads the track, holds it paused and silent (`crates/players`), and presses play so that it
starts on time. From then on each side compares where its player says it is with where it should
be. If the gap stays above a threshold, Orca seeks. It waits between corrections, because a jump
is audible (`crates/sync/src/drift.rs`).

The part that does this for one player is the follower (`crates/session/src/follow.rs`). It also
watches for what you do in the player itself. Press pause in Spotify and the Pod pauses, for both
of you. The hard part is telling your pause from the pause Orca just sent, so for a moment after
each of its own commands the follower does not read the player's changes as yours. The reasoning
and the numbers are in docs/architecture/synchronization.md.

### Who decides

The host's copy of the Pod is the only one that counts (`crates/session/src/host.rs`). Everything
either person does, in Orca or in a player, goes to it as a request. It answers every request,
and what it sends out is what both sides then do. The guest keeps a copy and replays the host's
events on it (`crates/session/src/guest.rs`).

## Where to look

| Folder | What it is | Start reading at |
| --- | --- | --- |
| `crates/protocol` | every message the two copies exchange | `src/message.rs` |
| `crates/transport` | the connection, codes, links | `src/listener.rs`, `src/guest.rs`, `src/doorbell.rs` |
| `crates/queue` | the shared queue | `src/edit.rs` for the host, `src/apply.rs` for the guest |
| `crates/sync` | clocks and drift | `src/clock.rs`, `src/drift.rs`, `src/tuning.rs` |
| `crates/session` | the rules of a Pod, and keeping one player on time | `src/host.rs`, `src/guest.rs`, `src/follow.rs`, and `tests/together.rs` for a whole Pod in a test |
| `crates/players` | steering Spotify and TIDAL | `src/win/player.rs`, and `src/sim.rs` for the fake one |
| `crates/catalog` | looking tracks up | `src/tidal.rs`, `src/spotify.rs`, `src/matching.rs` |
| `apps/desktop/src-tauri` | the window, startup | `src/startup.rs`, `src/players.rs` |
| `apps/desktop/src` | what you see | `App.svelte`, and `strings/` for every word on screen |

## What is missing

One piece: the engine that connects all of the above to the buttons. Until it exists the app
opens, shows your player, and stops there. The rules themselves run already, but only in tests,
against stand-ins for the two players.

## Questions people ask

### Why is there no server?

A Pod is two people, and one of them can be the server. There is nothing to run or pay for, and
nobody in the middle learns what you listen to. Orca does lean on two public services of the iroh
project. The lookup knows which public key can be reached where, and the relay passes encrypted
packets along. Neither can read a Pod.

### Why not send the audio?

Each person keeps their own subscription and their own sound quality, and the services' terms
forbid passing a stream on.

### Why does it seek, and not slow down or speed up?

Seeking is what both players accept through the Windows media controls. Whether they would accept
a speed change was not tested.

### Why is TIDAL slower to start a track?

TIDAL has no link that opens one track. The link opens
the album at its first track, and Orca presses next until it reaches the right one, muted.

### How close do the two players get?

Unknown so far. The numbers that exist are positions the
players report, which is not the same as what leaves the speakers.
