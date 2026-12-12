<!-- <wtl> project: orca | file: docs/LEDGER.md | author: watchthelight </wtl> -->
# Engineering ledger

Dated, append-only. Each entry says what was done, what ran, and what came out. Newest at the
bottom. Decisions live in `docs/decisions/`, the current picture lives in PROJECT_STATE.md, and this
file is the trail between them.

## 2026-12-11: gate G0, research and repository

### Repository

- Confirmed the GitHub account with `gh auth status` and over SSH: `watchthelight`.
- Created `watchthelight/Orca` as a private repository. Protected `main` against force pushes and
  deletion. No required checks yet, because CI did not exist at that point.
- Ported the owner's lint gate from his C4 repository: `scripts/scan.py`, `check_headers.py`,
  `slop_lint.py`, `precommit.py`, and the two git hooks. All three checks report 0 problems on the
  tree.
- Committed the directive verbatim at `docs/prompts/orca-directive.md` (commit `05efb36`).

### Upstream study

| Source | Commit | Result |
| --- | --- | --- |
| Attune | `021aa7c0cdd87f92ff14d7da34c7584098fd9222` | no license file; study only; decision 0001 |
| Luminous | `8b3730fc1bb42343a06e51d9b2e6a8e39773bf3e` (tag 2.4.8) | MIT; techniques recorded |
| Liquify | `c103c1473ad14b0b5646663d0d1f6a850584667b` | AGPL-3.0; techniques recorded in prose only |

Attune built and tested locally, mocked players only:

```
env -u CC cargo test -p attune-protocol -p attune-core -p attune-server
  -> built in 1 m 24 s; 207 passed, 0 failed (23, 19, 47, 51, 9, 44, 1, 13 per test binary)
node --test (five suites)
  -> 262 tests, 262 pass, 0 fail, about 97.6 s
npm run check:bridges
  -> exit 0
```

Attune's live path (restart both players with a debugging port, inject script) was not run. It is
outside what ORCA allows itself (decision 0002), and running it on the owner's machine needs his
explicit go-ahead.

NotchPixel (the app the directive calls PixelDock; the owner corrected the name): found only as the
installed Store package `KOREINDUSTRIES.NotchPixel` 0.5.140.0. No source anywhere. Recorded as a
limitation in docs/research/notchpixel.md.

### Provider feasibility

- The owner registered a third-party app named "Orca" in the TIDAL developer portal, with no
  redirect URI yet. Its client id and secret are in the owner's vault and in a DPAPI-protected file
  under `%LOCALAPPDATA%\orca-dev`. Neither is in git.
- `scripts/probes/tidal-api-probe.ps1`: token, search, tracks by id, single and batched ISRC lookup,
  cover art. All returned 200. Timings and details in docs/research/provider-capabilities.md.
- `scripts/probes/gsmtc-control-probe.ps1` on Spotify 1.3.13 and TIDAL 2.48.0: seek, play, pause,
  next, previous accepted on both; reaction times between 21 ms and 305 ms.
- `scripts/probes/uri-load-probe.ps1`: `spotify:track:<id>` loads and starts the exact track in
  about 0.7 s. `tidal://track/<id>?play=true` starts the track's album from item 1 in about 0.9 s.
  Four other TIDAL link forms were tried: one plays the album, three do nothing.
- `scripts/probes/tidal-load-probe.ps1`: link plus two `next` presses lands on the third track of an
  album in 1251 ms and 1261 ms (two runs), title verified.
- `scripts/probes/app-audio.ps1`: per-application volume set and read back on both players.
- The TIDAL account on the machine is in preview mode (30 s and 60 s excerpts). Full-track playback
  on TIDAL is untested.
- No Spotify developer app exists, so the Spotify Web API is untested.

During the audible tests the owner asked for both players to be turned down to 1 percent. Done
through `app-audio.ps1`, and the earlier levels (Spotify 0.63, TIDAL 1.00) were put back afterwards.
This is now a standing rule in CLAUDE.md.

State left on the machine after the tests:

- Spotify: paused, same track and position as before (25.8 s). Its play context is now the single
  track, because opening a track link replaces whatever was queued.
- TIDAL: paused, same track as before, near the start. Its play context is now the album instead of
  the artist's top tracks.
- Both player windows minimized.

### Records written

Research notes (commits `08d3bb7` to `88695e8`), decision records 0001 to 0004, ARCHITECTURE.md
baseline, SECURITY.md, CONTRIBUTING.md, CLAUDE.md, docs/LICENSING.md, CHANGELOG.md, README.md,
PROJECT_STATE.md, the CI workflow for the lint gate, issue templates, milestones G0 to G8.

## 2026-12-11 to 2026-12-12: protocol, shell and the engine crates

### What was built

- Transport spike over iroh (`spikes/link`, commits `dbf0f21` and `67c7fe7`), then decisions 0005
  and 0006 and the transport, invitation and protocol documents.
- `crates/protocol`: typed messages, framing, invitations and clock packets, checked against
  reference fixtures and vectors (`8c39af7` to `9afcacb`).
- The Tauri shell with its loading window (`e2d997f` to `929dae2`). Captures and timings are in
  docs/evidence/startup/README.md.
- The owner rejected the first look on 2026-12-11 and sent two corrections, kept word for word
  under docs/prompts. The Sunrise shell with the home and settings screens followed (`15c433c` to
  `21671a2`), and the icon and mark from his orca picture (`7330a24`, `0d0e150`, `a27c674`).
- Contracts between the engine crates (docs/architecture/engine.md, `a1b67be`), then the crates:
  queue (`f2d84be`), sync (`2ecd5c8`), transport (`674fd07`), players (`4cbae20`) and catalog
  (`e4f5f0e`). Transport, players and catalog were each written by a separate agent session against
  those contracts and checked before they were committed.

### What ran

- `cargo test --workspace --all-targets` at `e4f5f0e`: 357 passed, 9 ignored. Counts by crate are in
  PROJECT_STATE.md.
- `cargo test -p orca-transport --test live_relay -- --ignored --nocapture`, once, host and guest in
  one process on the development machine: host online after 3.14 s, a code open after 3.19 s, typed
  code to connected link in 0.629 s, path Direct on both ends, no relay address ignored. A relayed
  path and two separate networks were not tried.
- `cargo test -p orca-catalog -- --ignored`, once, with the TIDAL development credentials read from
  the protected local file into environment variables: token 142 ms, search 575 ms, ISRC lookup
  465 ms and 527 ms, lookup by id 714 ms, a match by title, artist and length with no ISRC 730 ms
  at confidence 95. No Spotify call was made, because there is no Spotify developer app.
- `crates/players/examples/live.rs`, by hand, with both players at 1 percent volume: the load,
  seek, silence and focus figures in PROJECT_STATE.md. The raw output of these runs was not kept,
  so those figures are what the session reported at the end of its runs.
- `pnpm desktop tauri dev` on 2026-12-12: the window opened. The picture in the README
  (docs/media/home.png) was taken from that build with `scripts/probes/window-capture.ps1`.

### State left on the machine

- Spotify: volume back at 0.63, paused, window minimized, on the test track at 10 s. Before the
  runs it was on another track at 65 s. That track was not put back, because the media controls
  give no id to reload it with. It gets put back by search after the last live test.
- TIDAL: volume 1.00, paused, window minimized, on the test track near the start, where it was.
- Leftover `spotify.exe --protocol-uri=...` helper processes from the link loads were closed.
  Five were still running at the end.

## 2026-12-12: front page and license

- The owner asked for a front page with the icon and a picture of the interface, then for a much
  shorter one whose only word on progress is "A WIP.". README.md is now a paragraph, that line,
  the capture of the home window, the two commands and the license. Progress and measurements stay
  in PROJECT_STATE.md.
- The owner chose the MIT license (#5). LICENSE added, the license field set in the Cargo
  workspace and both package files, docs/LICENSING.md updated. The origin of the orca picture is
  still to be written down there.
- Repository description and topics set on GitHub. The repository stays private.

## 2026-12-12: the repository is public

The owner asked for it ("Now make it public obviously"). Before the switch:

- Every version of every file in the history (505 blobs), all 72 commit messages, all 20 issues,
  the milestones and the repository description went through the rules of `scripts/scan.py`, plus
  a list of personal markers and the two values of the TIDAL development credentials, which were
  read from the protected local file and never printed. 0 findings. A planted e-mail address, home
  path and network address were all flagged, so the scan does find such things.
- All commits carry one author and committer, `watchthelight <admin@watchthelight.org>`. The
  remote has one branch and no tags.
- The 13 picture versions in the history carry no personal metadata.
- The repository has no Actions secrets or variables, no deploy keys, no webhooks, and no
  collaborator besides the owner. The workflow runs on `pull_request` with read-only permissions.

Then `gh repo edit --visibility public`. Checked without signing in: the page, the README and the
icon answer 200. GitHub reads the license as MIT. Turned on afterwards: secret scanning with push
protection, and dependency alerts. `main` is still protected against force pushes and deletion.

Written for the public state: docs/HOW-IT-WORKS.md, a current ARCHITECTURE.md, the app's name
spelled Orca outside the historical records (this ledger, the evidence files and the owner's
prompts keep what was written at the time).

Open and now more pressing: where the orca picture comes from (docs/LICENSING.md), and the
providers' rules for showing their marks.

## 2026-12-12: session crate and the synchronization design

- `crates/session` is written: the host's session (admission, intents, the timeline, the end of
  an item), the guest's session (its copy, missed events, coming back after a dropped link), the
  follower that keeps one player on the timeline and reads what the listener does in the player,
  and one object per side that joins session and follower for the engine.
- A harness runs both sides against each other in one test, with every message through the real
  framing and validation, a link with delay and jitter, and two stand-in players that take the
  times G0 measured. All four pairings of a Spotify-like and a TIDAL-like stand-in are covered.
- The harness found three faults, all fixed: the correction lead started from the time of a seek
  in a paused player (80 ms) where a correction is always a seek in a playing one (30 ms); after
  a pause the follower moved the player before the player had shown that it stood, and moved it
  again a second later; a play pressed late on purpose was judged as a slow player and raised
  the start estimate with every resume.
- It also showed two things about the design that are now written down as limits and not fixed:
  the last 0.6 s of every track is not played, and two tracks are about two seconds apart.
- docs/architecture/synchronization.md holds the design and the numbers, each from the test
  `measured` in `crates/session/tests/together.rs`. Status: Passed simulation. Nothing about the
  real players is claimed beyond the command times of G0.
- 397 tests pass in the workspace, 9 are ignored (`cargo test --workspace --all-targets`).
