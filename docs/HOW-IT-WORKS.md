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
| `crates/engine` | one side of a running Pod: everything above joined, and the views the screens are drawn from | `src/pod.rs`, `src/host.rs`, `src/guest.rs`, `src/view.rs` |
| `apps/desktop/src-tauri` | the window, startup, the tray icon and its menu, the commands a screen can send | `src/lib.rs`, `src/pod.rs`, `src/tray.rs`, `src/startup.rs` |
| `apps/desktop/src` | what you see | `App.svelte`, `screens/`, `pod/` for the parts of the Pod screen, and `strings/` for every word on screen |
| `scripts/e2e` | a script that drives two Orca windows through a whole Pod, and a page server that puts the built pages under the release program's content security policy for it | `two-instances.mjs`, `serve-bundle.mjs` |
| `scripts/probes` | measurements from outside the code: what the real players do, and what Orca and the browser under it connect to | `net-surface.ps1`, `leave-page.mjs`, and docs/evidence/network for what they found |

## From a button to the player

A click in the window becomes a command to the shell (`apps/desktop/src-tauri/src/pod.rs`), which
hands it to the engine (`crates/engine`). The engine is one task per side. It owns the session,
the connection, the player and the catalog, lets the session decide, carries out what the
session asks for, and after every change sends the window a new view: who is there, what plays,
the queue, and the measurements the strip at the bottom shows. The window draws that view and
keeps no state of its own about the Pod.

## What is missing

Two windows on one computer have been through a whole Pod with the real players, Spotify on one
side and TIDAL on the other (docs/evidence/e2e). Not done yet: a Pod between two computers.
Settings has a sign-in to your own service. Invitation links open Orca, but so far only
a test has opened one, never a click in a browser or a chat. "Copy link" gives an address on
`orca.watchthelight.org`. The page there is online since 2026-12-13. Version 1.0.0 does not
open such links yet, the next version does.
PROJECT_STATE.md has the list.

## Questions people ask

### Why is there no server?

A Pod is two people, and one of them can be the server. There is nothing to run or pay for, and
nobody in the middle learns what you listen to. Orca does lean on two public services of the iroh
project. The lookup knows which public key can be reached where, and the relay passes encrypted
packets along. Neither can read a Pod.

### What does it connect to?

At the home screen, nothing. During a Pod: the other person, the iroh project's relays and
lookup service, and the catalog and picture servers of the music services. The window is drawn
by Microsoft's WebView2, and that makes one connection of its own to a Microsoft server which
Orca could not turn off. All of this was measured. docs/architecture/threat-model.md has the
list, the records and what is still open. "Check for updates" in the settings asks GitHub, and
only when it is pressed.

### How does Orca update itself?

The button in the settings reads a small list from the newest release on GitHub. If the list
names a higher version, a second button downloads `Orca.exe` from that release. Orca checks
that the file carries the signature of its update key, with the right name and version, and
refuses it otherwise. Windows will not let a running program be overwritten, but it lets it be
renamed: Orca renames itself to `Orca.exe.old`, puts the new file under its own name and starts
again. The old file is removed at the next start. The code is `crates/update`, and
docs/decisions/0008-updates-on-request.md has the reasons.

### What happens when I click an invitation link?

The installer tells Windows that addresses starting with `orca://` belong to Orca, so Windows
starts Orca with the address. If Orca already runs, the new copy hands the address to the running
one and ends at once, because only one copy runs at a time. The shell checks the address with the
same rules the code field uses (`opened_link` in `apps/desktop/src-tauri/src/lib.rs`) and puts it
into that field. Nobody is contacted until you press Join. If you are in a Pod, Orca asks whether
to leave it first.

### What does Orca do while it sits in the tray?

The Pod keeps running, because it lives in the shell and not in the window. The window's page is
told that nobody can see it (`page_seen` in the same file), so it stops drawing and stops looking
for the music players until the window is back.

The first time a window is closed during a Pod, the shell leaves it open and tells the page
(`close-asked` in `src/lib.rs`). The page says where Orca goes and closes the window on the
answer, and remembers that it was said. From then on a close goes straight to the tray.

The tray icon's menu follows the Pod meanwhile (`apps/desktop/src-tauri/src/tray.rs`). It says
whether you host or are a guest and how the Pod stands, and you can play, pause, resync and leave
from there. Play, pause and resync go straight to the Pod. Leaving brings the window back, and a
host who is not alone is asked first. The line "In sync" is the same measurement the Pod screen
shows: your player is where the Pod is.

### What is the compact player?

The same window made small: 360 by 160, with the cover, the title, three buttons, the other
person and one line on how the Pod stands. The button for it is beside the queue button on the
Pod screen. The page asks the shell with one command (`compact_player` in
`apps/desktop/src-tauri/src/lib.rs`), and `src/compact.rs` remembers where the full window was
and how large, so "Full window" puts it back. The pin keeps the small window above other
windows. The line comes from `apps/desktop/src/lib/standing.ts`, the same rules the Pod screen
uses, so the two cannot say different things.

### How does a test read a tray menu?

A tray menu belongs to Windows and not to the page, so the end-to-end script cannot click it the
way it clicks a button. `scripts/probes/tray-menu.ps1` sends Orca the message Windows sends for a
right click on the icon. Orca opens its menu, the probe reads it with the menu calls of Windows,
closes it, and can send the command for one entry. From the menu event on, Orca runs the code it
runs for your click.

`scripts/probes/window-state.ps1` does the same kind of reading for the window: its size, whether
it is kept above others and whether its edge can be pulled. The test for the compact player
needs that, because a page does not know it.

### Why not send the audio?

Each person keeps their own subscription and their own sound quality, and the services' terms
forbid passing a stream on.

### Why does it seek, and not slow down or speed up?

Seeking is what both players accept, through their own page or the Windows media controls. Whether
they would accept a speed change was not tested.

### How does Orca press play in Spotify or TIDAL?

When Orca started the player, it presses the player's own play, pause and seek and moves its own
volume slider, through the same page it loads tracks with
(docs/decisions/0011-the-players-own-controls.md). That is quicker than the Windows media
controls, and the volume in Orca and in the player is the same one. When the player runs without
that page, or the page cannot do a press, Orca uses the Windows media controls and the volume mixer
instead.

### Why is TIDAL slower to start a track?

It was, and it is not when Orca started TIDAL. TIDAL has no link that opens one track: the link
opens the album at its first track, and Orca had to press next until it reached the right one.
Orca now starts Spotify and TIDAL with a debugging port that only programs on the same computer
can reach, and asks the player's own page to load the track, paused
(`crates/players/src/attach`). That takes under a second on both. A player that was already
running when Orca came up has no such port, so it is loaded through its link as before, and the
music player choice offers "Restart TIDAL" or "Restart Spotify" with the reason.

### Where does the search get its tracks?

From the player itself, when Orca started it. Orca asks the player's page to run the search the
player's own search field runs, and reads back the list: id, title, artists, album, length and
cover, and from TIDAL the ISRC (`crates/players/src/attach/tidal-catalog.js` and
`spotify-catalog.js`, checked in `crates/catalog/src/page.rs`). Nothing shows in the player while
that happens, and Orca does not read the player's sign-in. The other side finds its own version
of a track the same way: Spotify's search finds a track by its ISRC, TIDAL's does not, so on
TIDAL the track is searched by title and artist and compared. A player without the port cannot
be asked. Then the search uses the sign-in from Orca's settings, if there is one.

### How close do the two players get?

By what the players report: 69 and 87 ms apart while a track played, in the two Pods that were
measured, and at most 51 ms apart after a seek (docs/evidence/e2e/README.md). That is not the
same as what leaves the speakers, which nobody has measured yet.
