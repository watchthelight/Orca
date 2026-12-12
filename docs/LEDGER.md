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

## 2026-12-12: the engine, the Pod screens and two windows through a whole Pod

- `crates/engine` joins session, transport, player and catalog into one running task per side
  and gives the window a view to draw. The shell got the Pod commands, a tray icon and a reader
  for covers, and the interface got the name, join, waiting and Pod screens.
- `scripts/e2e/two-instances.mjs` starts two copies of the debug build, each with its own
  WebView2 folder and debugging port, and drives them through 20 steps of a Pod by what is on the
  page. With simulated players it passes (docs/evidence/e2e/sim.json).
- With the real players it took six runs. Run 1 stopped at the first track: Spotify no longer
  answered the Windows media controls, and a restart of Spotify cured it. Runs 2 and 3 passed.
  Run 3 showed the host's Spotify 99 ms ahead after the guest's seek, which led to
  `scripts/probes/seek-lag-probe.ps1`: Spotify reports a seek twice, and by the second report a
  seek takes 113 to 240 ms, where TIDAL takes 19 to 43 ms. The drift controller now learns the
  lead from every aimed seek and a Spotify side starts at 180 ms. Run 4 stopped at the skip,
  because Spotify showed the new title with the old length and the load called that the wrong
  track. The load now waits a second and a half for the two to agree. Runs 5 and 6 are the ones
  on record: Spotify hosting TIDAL and TIDAL hosting Spotify, both passed.
- The record is docs/evidence/e2e: the three result files, the two probe outputs that were kept,
  and what the numbers do and do not show. By the players' reported positions the two sides were
  69 and 87 ms apart while a track played. Nothing was measured between two machines or by ear.
- During these runs test windows were closed while a track loaded, and that left TIDAL muted in
  the Windows volume mixer once. A load now keeps a note on disk while it holds the mute, and the
  next start of Orca takes a leftover mute off. Checked on TIDAL by hand: muted with a note,
  Orca started, unmuted, note gone.
- Both players were set to 1 percent for the live runs and put back afterwards.

## 2026-12-12: the taskbar picture on the development machine

The owner's taskbar still showed the first icon for the debug build after the icon had changed.
Nothing in Orca carried the old picture. His taskbar is drawn by NotchPixel, which reads a
program's icon from the program file and keeps it by path, in memory and in its own folder. The
same build copied to a new path showed the orca at once. A change that set the window's large icon
was written, shown to make no difference there, and taken out again.

## 2026-12-12: the built pages under the release policy

- The Pod script had only run against the development server. `scripts/e2e/serve-bundle.mjs` now
  serves the built bundle with the policy of `tauri.conf.json` as a header and writes down what
  the WebView reports as blocked. With `--policy-reports` the script fails a run in which the
  policy blocked anything. The release program itself cannot be driven: it has no debugging port.
- Seven runs (docs/evidence/e2e/README.md). Three simulated ones came first: passed, failed at
  the drag of step 14, passed. The failure was not explained. 43 repeats of that drag in one Pod
  all moved the row. The owner was working on the machine, and real pointer input in a test
  window ends a drag the script is making. That is the likely cause and no more than that.
- Reading the drag code for it found a fault of its own: a row whose drag lost the pointer stayed
  dimmed until the next release on a handle. Fixed in `566a635`.
- Two live runs with Spotify hosting TIDAL passed. In the first the script recorded 20303 ms for
  the guest's position after the guest's seek and 6000 ms for the host's, while both windows
  showed 0:15 in the pictures taken a moment later. The script had read the guest's view before
  the host's answer reached it. Its check now waits for both sides to show one place (`5cfedc6`).
- The last two runs, one simulated and one live, have the policy step and are the ones on record
  (`bundle-sim.json`, `bundle-live.json`). Nothing was blocked, and both blocks made on purpose
  were reported.
- In the live runs each window showed its player's cover and the backdrop drawn from it. A
  simulated Pod shows no covers on the built pages, because the drawn covers belong to the
  development pages.
- During the first live run a watcher outside the repository saw each player's mute note appear
  at a load and go again: two loads on Spotify, three on TIDAL, each note gone within 2.6 s. Its
  output was not kept.
- The release program was started once and its home screen captured
  (docs/evidence/startup/release-pod-build.json).
- The owner allowed live runs to interrupt his music that day (docs/prompts/owner-messages.md).
  Both players went to 1 percent for each run and got their volumes back. Spotify was left
  paused on a track of the test: the recording he had been playing could not be found by link,
  and the link loads had replaced his queue in any case. TIDAL was left paused.

## 2026-12-12: what the program connects to, and the threat model

- Until now the documents said what Orca connects to from reading the code. Probes were written
  to see it from outside: `scripts/probes/net-surface.ps1` reads Windows' socket tables for Orca
  and the processes it starts, `net-log-read.py` reads the net log that a debug build's browser
  writes, and `ipc-at-close.mjs` and `leave-page.mjs` drive the main window through its
  debugging port. Method, records and limits are in docs/evidence/network/README.md.
- Orca's own process holds no socket at the home screen (`home-release.json`). In a Pod it
  listens on no TCP port and connects out on port 443 to the iroh project's lookup service and
  its four relays, and to nothing else (`pod-sim.json`). transport.md had said that the endpoint
  is bound while the app idles. It is bound at Create or Join, and the document now says so.
- Both copies of a Pod tried port 80 of three relays (`pod-sim-portal-check.json`). That is the
  transport library's check for a login page in the way, over plain http. It is turned off in
  `crates/transport/src/net.rs`, and the next record shows no port 80.
- The WebView2 runtime made requests of its own: a configuration fetch on a first start, an
  update question after 60 s with downloads over plain http (5,150,783 bytes in one run), and a
  lookup of the name `wpad` at every start. Nine runs with a switch that existed only for them
  showed which browser argument stops which. Three arguments went into every build. A
  connection to `substrate.office.com` stayed whatever was tried (#21).
- A question from a page to the shell goes to the browser's network stack when the main window
  is closing. With Tauri's default page address that was clear text to port 80 of this computer:
  4 requests and 3,027 bytes in one close (`ipc-at-close-http.txt`). With https addresses the
  browser tried port 443 instead and sent no request. With the argument
  `--host-resolver-rules="MAP * ~NOTFOUND"` it finds no address and opens no socket
  (`ipc-at-close.txt`).
- A page that asked to go to another site was taken there. A guard in the shell now keeps a
  window on its own pages. With the guard alone one request for the other site still left
  (8,555 bytes, `leave-page-guard-only.txt`), and with the name rule nothing does
  (`leave-page.txt`).
- The reader of the net log was wrong twice on the way. Its first version counted TCP sockets
  only and missed a request that left over QUIC. Its second could not tell a request that was
  sent from one that the browser answered from its cache, which made the first guard-only record
  look clean. The reader now says how many requests were written to a connection, the probe can
  give the browser a fresh profile, and the four leave-page records were taken again that way.
- The diagnostics export held the playing track's length to the millisecond, which all but names
  the recording. It was taken out.
- The match files in Orca's data folder hold each found track's simplified title and artists
  beside its ids. SECURITY.md had said they hold no titles, and was corrected.
- Windows Firewall holds no rule for Orca and blocks inbound traffic without a rule in all three
  profiles (`firewall.txt`, `scripts/probes/firewall-rules.ps1`).
- docs/architecture/threat-model.md was written from all this and closes G1 (#16). What it leaves
  open went into issues #21 (the runtime's own connection), #22 (relying on the iroh project's
  servers), #23 (no dependency audit) and #24 (WebRTC from a page, not tried).
- The two WebView findings are behavior of Tauri and WebView2 and not of Orca's code. Neither
  project has been told. That is the owner's call.

### State left on the machine

The probes started the program some dozens of times, and each start took the foreground for a
few seconds. The runs without the guard or the name rule sent requests to `example.org`, IANA's
example domain, from this machine. A TLS listener of the probe sat on loopback port 443 for
about ten seconds in two runs. Nothing was installed, and no firewall or system setting was
changed. The net logs and the files that map "other 1" to an address were kept outside the
repository.
