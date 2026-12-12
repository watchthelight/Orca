<!-- <wtl> project: orca | file: README.md | author: watchthelight </wtl> -->
<img align="right" width="124" src="docs/media/icon.png" alt="The Orca icon: a leaping orca on a pale yellow and peach tile">

# Orca

Orca is a Windows 11 app for two people who want to hear the same song at the same moment when one
of them pays for Spotify and the other for TIDAL. Listening together normally needs both people on
one service. Orca leaves each of you in your own player on your own subscription, keeps the two
players on the same recording at the same position, and gives you one queue to share.

A session is called a Pod. Whoever creates it is the host, and their copy of Orca holds the Pod for
as long as it lasts. The other person joins with a six-character code or a link. There are no
accounts and there is no Orca server in between. The music never passes through Orca either: each
player streams from its own service as it always does.

![The Orca window. Spotify is the selected music player. The buttons Create a Pod and Join a Pod are greyed out, and the line under them reads: This build cannot create or join Pods.](docs/media/home.png)

That is the real window, captured from the build at this commit. The two buttons are greyed out
because nothing behind them is connected yet, which is what the next section is about.

## Where it stands

You cannot listen with anyone yet. The parts exist and each has been tried on its own, but the
piece that joins them and the Pod screens are still being written.

- `crates/transport` is the encrypted link between the two copies, with invitations by code or by
  link. It has found its peer through the public lookup service and ended on a direct path, with
  both ends on one machine. Two machines in two homes have not been tried.
- `crates/players` drives the real desktop players: load a given track without a sound, hold it
  paused, then play, pause, seek and set the volume. Tried live against Spotify 1.3.13 and
  TIDAL 2.48.0.
- `crates/catalog` finds a track on the other service by its ISRC, or by title, artist and length
  when there is none. TIDAL lookups work live. Spotify is untested, because the project has no
  Spotify developer app yet.
- `crates/queue` and `crates/sync` are the shared queue and the clock and drift logic. They have
  only run in simulation.

`PROJECT_STATE.md` has the long version, with what was measured and by which script.

## Limits

- TIDAL cannot open a single track from a link. The link starts the track's album from the top, so
  Orca presses next until it gets there. Loading takes about 1.6 s on TIDAL against about 0.9 s
  on Spotify (`crates/players/examples/live.rs`, 2026-12-11).
- Orca corrects by seeking and never touches a player's speed, so a player that drifts gets a
  small jump now and then where a slower pull would be nicer.
- What Orca lines up is the position each player reports. Nobody has measured yet how close that
  is to what comes out of the speakers.
- The TIDAL account used for testing is in preview mode and plays 30 or 60 second excerpts, so
  nothing is proven against a paid TIDAL subscription.
- Both services' developer terms have clauses about combining them with another service. That
  decision is open and written up in `docs/research/provider-interfaces.md`.

## How it works

Orca plays no music itself. Each copy drives the desktop player next to it through the Windows
media controls (the ones the media keys on a keyboard use) and the player's own links, and looks
tracks up in that service's public catalog. That is why you keep your own subscription and sound
quality, and it is also where most of the limits above come from.

```
 host                                                    guest
 Spotify desktop app                                     TIDAL desktop app
        ^  media controls, links                                ^
        |                                                       |
   Orca (holds the Pod) <---- encrypted, peer to peer ----> Orca
   queue, timeline, clock       track identity, playhead,
                                queue changes, clock pings
```

The host's copy decides what plays and when. The guest's copy asks for changes, the host commits
them and tells both sides, and each side keeps its own player on the shared timeline.

## Running it

There is no installer yet. From source you need Windows 11, Rust (rustup picks up the pinned
version from `rust-toolchain.toml`), Node 22.12 or later and pnpm 10.

```sh
pnpm install
pnpm desktop tauri dev
```

`CONTRIBUTING.md` covers the commit hooks and the checks.

## The icon

![The Orca icon at every size from 16 to 256 pixels, on a light and on a dark ground](docs/media/icon-sizes.png)

`scripts/design/mark.py` builds all of these from one 360 pixel picture of the orca,
`docs/design/identity/orca-corrected.png`. It traces the picture into curves and draws each size
from those curves separately, which lets the smallest sizes give the orca a little more of the
tile.

## What is where

- `apps/desktop` is the app: a Tauri shell in Rust with the interface in Svelte.
- `crates` holds everything that does not depend on the shell.
- `docs/architecture` describes how the parts work, `docs/research` what was measured before
  building, and `docs/decisions` why the larger choices went the way they did.
- `docs/prompts` has the briefs the project is built from, word for word.
- `scripts` has the checks the commit hook runs and the probes that drive the real players.

## License

None yet, so all rights are reserved for now.
