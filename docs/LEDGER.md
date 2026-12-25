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

## 2026-12-12: CI, the audit, the installer, the release workflow and invitation links

### CI and the audit

- Version 0.1.0 went into the workspace, the package files and `tauri.conf.json` (`de3eeb7`).
- `.github/workflows/ci.yml` got three jobs beside the lint gate (`c81e17b`): the protocol
  fixtures against the Python implementation, the Rust job on Windows (`cargo fmt`, clippy with
  warnings as errors, the workspace's tests), and the interface job (`svelte-check`, the tests,
  the build). Run 49002568834 on `0a81e1d` passed all four. The Rust job took 15 min 40 s.
- Every action in a workflow is named by the commit of a release. cargo-deny, cargo-about and
  pnpm are fetched as release files and held to a SHA-256 that is written in the workflow.
- `.github/workflows/audit.yml` with `deny.toml` (`6162fb6`, #23) runs `cargo deny check` over
  what is built for Windows, and `pnpm audit`, on every push and every Monday. Run 49002569213
  on `0a81e1d` printed "advisories ok, bans ok, licenses ok, sources ok" and "No known
  vulnerabilities found". The run before it, 49002205497, passed too.
- One advisory is set aside by its id, `RUSTSEC-2026-0543`: chrono is given up by its authors, it
  comes in through iroh's netwatch and through wmi, and it has no successor version. Nothing in
  Orca's own code uses it.
- The rules also keep out OpenSSL, native-tls and aws-lc, so that ring stays the one set of
  cryptographic primitives, and the two port mapping crates of decision 0005. Crates come from
  crates.io only. Five crates under the Mozilla Public License 2.0 and one under
  CDLA-Permissive-2.0 are allowed by name.
- `svelte` moved to the production dependencies (`10e59ec`). Its code ends up in the pages, so
  the audit and the notices have to see it as shipped. `pnpm audit` runs over all packages.
- No ESLint was added. The interface is linted by `svelte-check` with warnings as errors and by
  strict TypeScript.
- A push to `main` cancelled the CI run of the commit before it (run 49002205524 on `6162fb6`).
  The runs of one pull request still replace each other, and every commit on `main` now keeps
  its own run (`d12a00e`).

### The installer and the notices

- NSIS only, for one account, without administrator rights and without updater files
  (`19ce417`). The step for the WebView2 runtime is set to `skip`: Tauri's default puts a step
  into the installer that downloads Microsoft's setup program and runs it, and an installer of
  Orca should fetch nothing. Windows 11 comes with the runtime. A machine without it was not
  tried.
- The portable file is the release `orca.exe` as the build left it. It keeps its data in the same
  folder as an installed Orca and registers nothing.
- `scripts/notices/build.mjs` writes the license notices at release time from what is installed
  for the build, with cargo-about for the crates (`23f9775`). The installer puts the file next to
  the program. It is not kept in the repository.
- The notices name the same 383 crates on the development machine and on GitHub's, from the
  same lock file, but hold 207 license texts here and 212 there. The five more are Rust source
  files of the ring crate. cargo-about takes a source file for a license text when its header
  carries the ISC text, and it took 19 such files there and 14 here. Why the two machines pick
  differently was not found. No crate is missing from either file.

### The release workflow and its two trials

- `.github/workflows/release.yml` (`0a81e1d`, `b641f5c`) has three jobs. `build` makes the
  installer, the portable program, the notices and their SHA-256 sums, with no cache. `verify`
  runs on a second machine that built nothing. `draft` runs for a tag only, attests the files
  and makes a release draft from `docs/releases/<tag>.md`. Only the owner publishes a draft.
- Trial 49002580397 on `0a81e1d` failed in `verify`, at a check of the workflow's own that was
  wrong. It asked for the installed program to be the portable one, byte for byte. The two
  differ in three bytes: Tauri's bundler writes the kind of package into the copy inside an
  installer (`__TAURI_BUNDLE_TYPE_VAR_NSS`, where the plain program has `..._UNK`). Measured
  here on a local build: both files 15,629,824 bytes, the mark once in each, and the plain one
  with `NSS` written in has the SHA-256 of the installer's copy. The check now does that.
- Trial 49005464727 on `94f5e8e` passed `build` and `verify`
  (docs/evidence/release/README.md). On a machine that had never run Orca the build installed
  for one account, registered the link scheme, started, showed its window, listened on no TCP
  port, took two invitation links with one copy running, and uninstalled with the scheme gone.
  The picture of that machine's screen shows the screen that asks for a name, which is where a
  link leads there.
- The trial ran from a branch, `trial/links`, so that `main` gets the work and its records in
  one push. The branch was deleted afterwards.
- `draft` and the attestation have not run. No tag exists.

### Invitation links and one running copy (`08dd146`, `a4e9646`)

- The Tauri project's single-instance plugin is the one plugin in the shell. A second start
  hands its arguments to the first through a window message and ends with code 0. Any program of
  the same account can send that message, which gives it nothing that starting Orca with
  arguments would not. The plugin still takes an older form of the message in which `|` splits
  the arguments.
- The deep-link plugin is not compiled in. The installer registers the `orca` scheme for the
  account from the `plugins.deep-link` entry in `tauri.conf.json`, which the bundler reads
  without the plugin, and Windows then starts Orca with the address as an argument.
- Each argument is checked alone by the invitation grammar of `crates/protocol`. One that passes
  is put into the code field. Nothing is dialed before Join is pressed. In a Pod the window asks
  first ("End Pod?" or "Leave Pod?"), and Cancel keeps the Pod. No other argument means anything
  to a release build.
- `ORCA_DEV_MANY` lets a debug build run next to others, for the end-to-end script and the page
  probes. A release build has no such switch.
- `scripts/probes/open-link.mjs` drives an embedded debug build through all of it and reads the
  page. Its record holds on all eight lines (docs/evidence/links/open-link.txt).
- Not tried: a link clicked in a browser or a chat program, and whether Windows lets the window
  come to the front for a link.

### The page of a window nobody sees (`001e49e`)

- The first run of the link probe showed that the page of a window in the tray went on calling
  itself visible. WebView2 hears nothing about the window around it, and neither Tauri's runtime
  nor wry tells it. The page drew frames for nobody, and its timer that looks for the music
  players ran every 2.5 s.
- The shell now hides the webview when the main window goes to the tray or is minimized, and
  shows it when the window is back. The page's own rule about looking only while seen then
  works. The Pod runs in the shell and is not touched.
- A minimize arrives as a resize event, and Tauri's runtime puts the page's size into that event
  in place of the window's, so a size of zero never shows. The window is asked whether it is
  minimized.
- The probe reads the page in the tray, minimized, and after the window is back through Windows
  and through a second start (lines 4, 7 and 8 of the record).
- The window was captured once before a minimize and 120 ms, 0.6 s and 1.9 s after it was put
  back. A sample of each capture held the same 258 colors, and the one at 120 ms was looked at
  and shows the home screen. The captures were not kept. A window coming back from the tray was
  not captured.
- What the change saves in processor time was not measured.

### State left behind

On the development machine the link probe starts Orca about ten times in a run and ran several
times, and each start took the foreground. Every run created and ended one simulated Pod, which
reached the iroh project's lookup service and relays. Nothing was installed here and nothing was
written to the registry: the installer ran on GitHub's machines only, and one file was taken out
of it with 7-Zip for the comparison of the mark. On GitHub the two trials left their files as run
artifacts for 30 days.

## 2026-12-12: the records taken again, and a window that stood still

### The checks on `main`

- `4ae3ef8` on `main`: CI run 49007278265 and audit run 49007278284 passed.
- A third trial of the release workflow, run 49007316810, built and verified on `main` at the
  same commit (`7d7670e`, docs/evidence/release). Its files were downloaded and matched the
  run's sums.

### A window that stood still

- The first run for the new Pod record, started 18:02:42 UTC, sat for 709.5 s in its second
  step and then failed on an invitation code that had run out. The browser under the guest's
  window had stopped answering a few seconds after its start, and it went on by itself at
  18:14:33. What was read during the wait and afterwards is in docs/evidence/e2e/README.md, "A
  window that stopped answering".
- No crash, no hang report, no display or power event, no suspended thread. The owner was not at
  the machine.
- The one thing that lines up is Windows' Microsoft account service. Its log has a token request
  3 s after the start and the next one in the second the browser went on, and the browser
  started threads in the runtime's sign-in library in that second. Two single starts later the
  same day show the same request 3 s in, once with the connection to `substrate.office.com`
  right after it. So the runtime asks Windows for an account token at its start, and the
  browser seems to have waited on that path. Nobody saw what its main thread was waiting for.
  The cause is not established (#25).
- Windows' event logs and System Informer's thread list were read for this. Only times and
  kinds of entries are kept. No log text and nothing about an account is in the repository.
- For comparison a browser of a test window was suspended from outside, twice. Its window gave
  a blank capture once and none within two minutes the other time, and its threads read
  "Suspended". The stalled window had shown its page, so it was probably not stopped from
  outside.
- Decision: `send` in `scripts/e2e/two-instances.mjs` gives a window 30 s, then the run fails,
  lists what the window's processes are doing (`scripts/probes/process-threads.ps1`) and ends
  what the windows started (`1dccc7a`). The suspended browser was the test of it
  (`silent-window.json`).
- Decision: the two starts in the script stay back to back. Spacing them would be a patch on a
  mechanism nobody has shown, and it would hide a repeat that the time limit now reports.
- Decision: the stall does not hold the tag back. It was seen once in twelve starts of a pair,
  the product runs one copy on a machine, and the release notes name it. It stays open as #25.
- Not done: telling Microsoft or the Tauri project. That is the owner's call (PROJECT_STATE.md,
  item 14).

### The records taken again

- The Pod on the built pages, the release program at the home screen, the two page probes and
  the firewall record, all at the source of `4ae3ef8` and on runtime 159.0.4402.55 (`3dc7dd4`,
  `c613a47`). Each says what the record before it said: `orca.exe` listens on no TCP port,
  holds no socket at the home screen and connects out on port 443 to the lookup service and
  four relays in a Pod. The WebView holds its one connection to `substrate.office.com`.
- Decision: the home-screen record comes from the portable program that GitHub's machines
  built in the third trial, not from a build on the development machine. It is the kind of file
  a release hands out, and it was started without being installed.
- Decision: the new simulated run is kept beside the old one, as `bundle-sim-4ae3ef8.json`, so
  that the numbers before and after the link work can both be read.
- While following, the simulated player sat 25 to 26 ms behind the Pod's position in this run,
  30.5 and 45.5 ms in the run before it and 43 to 44 ms in `bundle-sim.json`. The cause is
  still not looked into.
- The entries under "Unreleased" in CHANGELOG.md moved to 0.1.0, as docs/RELEASING.md asks
  before a tag.

### State left behind

On the development machine: Orca's test windows opened about fifteen times on the main screen,
twelve of them as a pair, and each took the foreground. Four simulated Pods were created and
reached the iroh project's lookup service and relays. Two browser processes of test windows
were suspended and then ended, and the test programs were ended by force where they did not
end by themselves. The portable program of the third trial ran for about a minute and a half
from a scratch folder. It used Orca's real data folder, and nothing was installed or written to
the registry. Windows' event logs, the power settings and the state of two services were read,
and no service was started, stopped or changed. On GitHub: issue #25, and the files of run
49007316810 as an artifact for 30 days.

## 2026-12-12: the tag `v0.1.0` and its draft

### Before the tag

- CI passed at `b0a2650` (run 49013203747: gate, protocol, interface, rust) and the audit too
  (run 49013203866).
- `git fetch --tags` brought nothing, no tag and no release existed, and the versions in
  `Cargo.toml` and `apps/desktop/package.json` read 0.1.0.
- `git diff --stat 4ae3ef8 b0a2650` over the crates, the app, the lock files, the workflows and
  the build scripts printed nothing. What the third trial built and tried is what the tag
  builds.
- The `draft` job had never run. Its first step, `sha256sum --check --strict` on the sums file,
  was run in Git Bash on the files of the third trial and held, and the sums file has plain
  line ends. That ruled out the one failure of that job that could be seen coming.

### The tag and the run

- `git tag v0.1.0 b0a2650` and `git push origin v0.1.0` at 19:10 UTC. Run 49014450873 took
  eight minutes: `build`, `verify` and `draft` passed at the first attempt
  (docs/evidence/release/tag-49014450873.txt).
- The draft is a prerelease named "Orca v0.1.0" with four files. Downloaded from it, the three
  files matched the sums and `gh attestation verify` accepted each.
- Decision: the attestation counts as part of a release draft, which a session may make
  without asking. It is a public entry in Sigstore's transparency log that cannot be taken
  back. It names the repository, the workflow, the tag, the commit and three SHA-256 values,
  all of which the public repository shows anyway.
- Decision: the draft's files were not installed or started on the development machine. The
  installed program of the same files ran on GitHub's second machine, and an install on the
  owner's machine is the owner's to do (docs/RELEASING.md, step 6).
- Found while reading the sums: the installer and the portable program have other SHA-256
  values than in the third trial, with the same source. The two portable programs differ in
  24 of 15646208 bytes: the linker's time stamp, three copies of it and one identifier of 16
  bytes. A release cannot be checked by building it again. Nothing was changed for that.
- Publishing stays with the owner. A fix after this goes out under a new version.

### State left behind

On GitHub: the tag `v0.1.0`, the draft prerelease with its four files, attestation 80344792 of
the repository, entry 4371815070 in Sigstore's transparency log, and the run's files as an
artifact for 30 days. On the development machine: the draft's four files in a scratch folder,
and nothing installed or started.

## 2026-12-12: the Pod on the tray menu

### Before it

- CI passed at `3396c3d`, the commit that recorded the tag (run 49016112023: gate, protocol,
  interface, rust), and so did the audit (run 49016111981).

### What was built

- The Pod entries of the tray menu, the part of the directive's tray list (section 20) that was
  missing: host or guest, one line on how the Pod stands, play or pause, resync, and leaving or
  ending the Pod (`845bc07` for the page, `4e7f232` for the shell). The tray has its own module
  now, `apps/desktop/src-tauri/src/tray.rs`.
- Every line comes from the engine's view and from this side's follower. "In sync" stands there
  only while the follower holds the Pod's position, which is the rule of the page's line of
  measurements.
- `scripts/probes/tray-menu.ps1` reads the menu as Windows holds it and chooses entries
  (`a6c610e`). The end-to-end script takes six steps on the tray icons (`f4290e9`). The run on
  record held 27 of 27 steps with simulated players (docs/evidence/e2e/README.md, "The tray
  icons").

### Decisions

- Two menus are made at the start, one for a window in no Pod and one for a window in a Pod. The
  entries of the second are changed in place, and the icon is handed the one that applies. No
  menu is made or dropped while Orca runs.
- The Pod menu reads, from the top: Open Orca, a line, the role and the status, a line, the
  three actions, a line, Quit. The role and the status are greyed out because they are not
  actions.
- The status says "Connected" when both people are there and nothing plays, so nothing has to
  be held. The page shows no word in that state. A menu line cannot be empty.
- "Guest", "Not in a Pod", "Open Orca" and "Quit" are the tray's own words. Every other word is
  one the page has, and a test in the shell compares the spelling with the page's catalog
  (`words_the_page_has_too_are_spelled_as_the_page_spells_them`).
- The tooltip stays "Orca".
- An entry that cannot work is greyed out, and its text or the line above it says why: "Nothing
  is playing", "The host has locked playback.", or the status of a guest who is cut off.
- Play, pause and resync go from the shell to the engine and need no page. When the Pod refuses
  one, the window comes up and the Pod screen says why, because a menu that has closed cannot.
- Leaving or ending on the tray brings the window up. A host with somebody else in the Pod is
  asked first, with the words of the Pod screen's own question. A guest, and a host who is
  alone, leave at once and land on the home screen.
- Of two questions raised on the tray the later one is shown. Leave Pod takes a waiting quit
  question away, and Cancel on the quit question takes a waiting leave question with it.
- A name comes from the other person and stands in the line "<name> wants to join". In a menu
  an `&` marks a shortcut key, so every `&` of that line is doubled and shows as one.
- A report about a Pod carries the Pod's number, and the menu drops a report with another
  number. A Pod that is gone cannot write into the menu of the next one.
- `linkTitle` and `linkConfirm` in the catalog of interface strings became `leaveTitle` and
  `leaveConfirm`, because two questions use them now.
- The laboratory got no state for the new question. It is the component of the quit question,
  which the laboratory shows.

### Found on the way

- The menu could be opened from a script on the development machine. The tray-icon crate does
  nothing with a click unless Windows tells it where the icon is, and that call succeeded in
  every reading.
- The first two runs failed on the script's own expectations, not on the program: a dividing
  line the script did not expect, and the word "Connected" looked up under a wrong name.

### Not done

- The End Pod button of the tray's question was not pressed in a run, no refusal was brought
  about, and nobody clicked the icon by hand in a Pod. The real players were not used.
- With a page that stands still (#25), Quit, Leave Pod and End Pod on the tray do nothing that
  can be seen, because the page asks or leaves.
- A notice when the window hides, the compact player and always on top.

### State left behind

On the development machine: debug copies of Orca were started eleven times on the main screen,
ten of them as five pairs, and each took the foreground. Their tray menus opened at the pointer
for a moment at every reading and every choice the script made. Eight simulated Pods were
created and reached the iroh project's lookup service and relays. Nothing was installed and no
player was touched. On GitHub: the commits, and nothing else.

## 2026-12-12: the compact player

### Before it

- CI passed at `3d81644`, the commit that recorded the tray work (run 49019681391), and so did
  the audit (run 49019681168).

### What was built

- The compact player of the directive's section 20: the Pod in a window of 360 by 160 with the
  cover, the title and artists, previous, play or pause and next, the other person, and one
  line with a small mark on how the Pod stands. Always on top is a switch in it
  (`65c5893` for the shell, `eeffa32` for the page).
- The rules for what a screen says about a Pod moved into one file,
  `apps/desktop/src/lib/standing.ts`, and the cover's fade into
  `apps/desktop/src/pod/Artwork.svelte`, so the Pod screen, the screen after a Pod and the
  compact player read the same rules (`bcb5ade`).
- `scripts/probes/window-state.ps1` reads how the window stands as Windows holds it, and the
  end-to-end script takes one step in the compact player (`fa6b27f`). The run on record held 28
  of 28 steps with simulated players on the built pages (docs/evidence/e2e/README.md, "The
  compact player").

### Decisions

- The compact player is the main window made small, with the same page in it. A second window
  would need its own grants and its own copy of the Pod's state.
- The page gets one command, `compact_player(on, on_top)`, and not Tauri's general grants for a
  window's size, place and standing above others. The most a page can do with it is make its
  own window 360 by 160 and keep that above other windows.
- The compact window has no edge to pull and cannot be maximized, so a double click on it does
  nothing. It is moved by dragging anywhere that is not a control.
- It first stands with its lower right corner on the full window's lower right corner, which is
  where the control is that was pressed. Later it stands where it was left, as long as a display
  is still there.
- Going back puts the window where it was, at its size, with its least size, and maximized if
  it was. The full window is never kept above others.
- Always on top is off until it is switched on, and the choice is kept in the profile.
- Between the two sizes the page shows only its ground, so neither layout is drawn at the
  other's size. The page waits for its own width to change, for at most 800 ms, and not for a
  drawn frame, because a hidden window draws none.
- The compact player is a face of the Pod screen and no screen of its own, so what the Pod
  screen does for a host goes on: a refusal, or a window that cannot be changed, is said in the
  compact player's line.
- A join request is answered in the compact player: the name, the four digits, and Let in or
  Decline. Growing the window for it would take it from above the other windows at the moment
  somebody is asked something.
- The window grows back by itself in two cases only: the Pod is gone, or a question has to be
  answered for which the shell has already brought the window up (quitting, End Pod on the
  tray, an invitation link).
- A Pod that is over shows why, with Home under it.
- The line says the first thing that fits: the connection, somebody at the door, this side's
  player, the other person, then In sync, Syncing or Connected. Without trouble it is the line
  of the tray menu. The mark beside it is filled only while the player holds the Pod's position.
- The three buttons the Pod screen offers for a track one side cannot play are not in the
  compact player. Its line names the trouble.
- A page that loads asks for the full window once. A reload while compact cannot leave the full
  layout in a small window.
- `ORCA_DEV_SIZE` now lowers the least size of a debug window when it asks for less, and the
  laboratory takes `compact=1`, so the compact layout can be looked at in any state.

### Found on the way

- `ORCA_DEV_AT` is in the units of the display it lands on. For the display at 150 percent that
  begins at -2560, the corner -2400,120 in pixels is asked for as -1600,80. A place that is on
  no display is dropped and Windows chooses one.
- A scratch script of mine hung twice because it connected to the loading window's page, which
  closes. The end-to-end script picks its page by address and was not affected.
- The owner saw the old icon in his taskbar for the test windows. Measured again: the icon
  file, the icon Windows reads from the rebuilt program and the running window's icon are the
  orca. The taskbar there is NotchPixel's and keeps its own picture until it is restarted
  (CLAUDE.md, "Build notes").

### Not done

- The compact player was not used with the real players, not pressed or dragged by hand, and
  not run on the display at 150 percent by the end-to-end script.
- No run answered a join request in it, brought a refusal about, or raised a question while the
  window was compact.
- A notice when the window hides to the tray.

### State left behind

On the development machine: debug copies of Orca were started 27 times, most for one picture
each, all on the main screen but one, which stood on the display at 150 percent. Two pairs ran a
simulated Pod, reached the iroh project's lookup service and relays, and opened their tray
menus at the pointer as before. Two scratch runs that hung were ended by hand with everything
they had started. Nothing was installed and no player was touched. On GitHub: the commits, and
nothing else.

## 2026-12-12: the design audit

### What was done

- The interface was captured on a real window in 33 states at 1100 by 740, five at the least
  size, one at 1900 by 1000, two on the display at 150 percent, and the compact player, all
  through the design laboratory with its drawn covers. Every capture was looked at, and laid
  beside the owner's three mockups.
- docs/design/visual-audit.md lists six problems with what is wrong, which principle it
  breaks, what changed and why. Two are fixed, four are open.
- The documents the correction asks for were written: visual-direction.md,
  environment-state-machine.md, geometry.md. Two source files had pointed at them since the
  correction without the files being there.

### Decisions

- The cover behind the Pod screen is darkened by its lightest 4 percent, to a relative
  luminance of 0.08. The mean let a dark cover with a sun in it stay light where the sun is,
  under the queue's text. The soft text color went from 72 to 82 percent. No panel was put
  under the queue: the owner's layout has no card there.
- The soft text is left at 4.3 to 1 in the lightest half percent of three covers. Reaching 4.5
  there would make pale covers close to black.
- The blur grows with the window, 2.6 percent of its longer side between 24 and 56 pixels.
- No second composition was built. The correction asks for two to be compared, and the owner
  then sent his own layout and named it the one he prefers. It is said so in the audit and in
  the state file, and it is his to ask for again.
- No file of anti-patterns. The visual direction has a section on what stays out, and the
  correction says not to make files only to fill its list.
- The type sizes stay at what Windows uses. The mockups show larger type against their window,
  but their window size is not known.

### Measured

`scripts/probes/backdrop-contrast.py` on captures before and after, main text and soft text in
the lightest half percent of the queue's column: muted 5.7 and 3.8 to 6.7 and 5.1, dark 11.4
and 6.7 to 11.5 and 8.3, bright 3.6 and 2.7 to 5.4 and 4.3, one color 4.0 and 2.9 to 7.1 and
5.4, saturated 3.2 and 2.4 to 5.6 and 4.4, warm 2.7 and 2.1 to 5.6 and 4.4.

The runtime was asked through the debugging port of a laboratory window: it supports
`corner-shape: superellipse(1.7)`, and a control with a design radius of 10 has a computed
radius of 15 pixels.

### Not done

- Displays at 125 and 200 percent, a window maximized by Windows, buffering, quick skipping,
  two people changing the queue at once, keyboard and pointer states.
- The four open problems of the audit.
- The rest of #18, and #17.

### State left behind

On the development machine: about 60 debug copies of Orca were started for one picture each
and ended, on the third display, with two on the display at 150 percent. One was ended by
program name and not by process id, at a time when no other copy ran. No player was touched,
nothing was installed. On GitHub: the commits, and nothing else.

## 2026-12-12: closing the window during a Pod

### What was built

The first close of the window during a Pod no longer hides it at once. The shell leaves the
window open and sends the page `close-asked`. The page asks "Close the window?" and says that
the Pod goes on and that Orca stays in the tray. On the answer the page closes its window
again, and that close hides it. The answer is kept with the listener's other choices, so the
question comes once. A listener who has answered before gets no question: the page closes the
window as soon as the event arrives.

### Decisions

- A question in the window and not a Windows notification. A notification needs a plugin and
  a permission the main window does not have now, and Windows may hold it back in a quiet
  mode. The question is the same part the other questions use.
- The shell asks the page once per run and no more. A page that does not answer cannot keep
  its window open: the next close hides it.
- No new command. The page closes its own window with the permission the title bar already
  uses.
- In the compact player the window becomes the full one for the question, as it does for the
  other questions.

### Measured

`scripts/e2e/two-instances.mjs` on the development pages with the stand-in players: 27 of 27
steps in 70 s, with the question answered in step 11
(docs/evidence/e2e/dev-sim-close-question.json). The question was looked at in a laboratory
window (`ORCA_DEV_LAB="playing&close=1"`).

### Not done

- The run after the answer, where the window closes without a question, was not run.
- The built pages and the live players were not run again.

### State left behind

On the development machine: one laboratory window and one pair of test windows were started
and ended. The pair opened the tray menus at the pointer, as every run of the script does. No
player was touched.

## 2026-12-12: the audit's open problems, a second look

- The Pod column: `width: min(100%, max(1280px, 160vh))`. Measured on two captures at 1900 by
  1000 with the saturated cover: the cover went from 567 to 657 pixels, and the content's left
  edge from 335 to 175 pixels. The window at 1100 by 740 and the least size are not touched by
  the rule, because 160vh is below 1280 there.
- Saturation rising with the darkening was tried for the gray room of a pale cover, looked at
  on captures of the pale and the warm cover, and taken back. The audit says what it showed.
- The small cover at the least size was looked at again and left. The capture reads as a
  balanced window, and the rows that take the height are the people, the timeline and the
  controls, which keep their sizes.

## 2026-12-12: clearing the track matches

The threat model listed the match files as kept for good (item 11 of its open list). Settings
now has "Clear matches". The shell's `clear_matches` removes `matches-spotify.json` and
`matches-tidal.json` from Orca's data folder and says how many there were. It takes no
argument. During a Pod it refuses, because the Pod's resolver holds the matches in memory and
would write them out again, and the page says to leave the Pod first. The settings screen is
only reached outside a Pod, so that answer is a backstop.

Checked: one test of the removal in a temporary folder (two files go, a third stays, a second
call removes nothing). On a real window at the home screen the command answered "removed 0",
read through the debugging port: the data folder held no match files, because the last runs
used the stand-in players. Not run: clearing files that a real Pod wrote. The screen was
looked at in a laboratory window.

State left behind on the development machine: two test windows started and ended, the second
by its process id. Nothing was removed from Orca's data folder.

## 2026-12-12: the built pages after the day's changes

`scripts/e2e/two-instances.mjs --policy-reports` on the pages built at `21c64aa`, served by
`scripts/e2e/serve-bundle.mjs` under the release policy, stand-in players: 28 of 28 steps in
68 s, nothing blocked (docs/evidence/e2e/bundle-sim-21c64aa.json).

Two runs before it do not count and are not recorded as results. The first used the program
with the pages inside, which the script cannot drive. The second ran against the development
server, which was still listening on port 1420 after its task had been stopped, so the page
server could not start and the policy step had nothing to read. The development server's
process was then ended by its process id.

## 2026-12-12: sign-in in Settings

The owner reported that the Spotify developer app exists and that the TIDAL app has its
redirect address (#2, #3). The sign-in code in `crates/catalog` (authorization code with PKCE,
a loopback listener for one answer, the refresh token in the Windows Credential Manager) had
no screen. It has one now: Settings lists Spotify and TIDAL with Sign in, Cancel while the
browser is out, and Sign out. The shell's `accounts` module holds one token source per service
and opens the service's page through Windows. A Pod takes the listener's own catalog from it
and falls back to development credentials. The client ids come from the environment at start
or from the build. A build without one shows that service's button disabled with the reason.
The release workflow passes both from repository variables.

Checked:

- `scripts/probes/client-id-known.sh`: Spotify's token endpoint answers `invalid_grant` for
  Orca's client id and `invalid_client` for a made-up one, so the id read from the owner's
  screenshot is one Spotify knows.
- The authorize addresses tell nothing without a person: Spotify sends any id to its login
  page, and TIDAL's answers a request that is not a browser with status 403. TIDAL's token
  endpoint gives the same refusal for a right and a wrong id. Neither was pressed further.
- One real debug window with both ids: `accounts` listed both services as available and not
  signed in. A Spotify sign-in was started through the debugging port. While it waited the
  list said so, a TIDAL sign-in was refused as busy, a cancel ended the first one as
  cancelled, and nothing listened on port 43117 afterwards. Windows reported the address as
  opened. Nobody looked at the browser.
- Tests: two in the shell, four on the page side, and the flow's own in the crate.
  The settings screen was looked at in a laboratory window.

Not tested: a sign-in that comes back, whether each redirect address is registered, the
Spotify app's user list, a search on a sign-in token, TIDAL's token trade without a client
secret, and the release build with the ids.

State left behind on the development machine: one tab opened in the owner's browser on
Spotify's sign-in page, one test window started and ended by its process id, the development
server started and ended by its process id. Nothing was written to the Windows Credential
Manager.

## 2026-12-12: a relay that was left out, and a run after sign-in

A guest's dial already knew when an invitation named a relay outside this build's list and
counted it (`relay_ignored` in the transport, with a test). The engine dropped that. It now
keeps it for the life of the Pod and the sync panel shows one line above its measurements.
Hosts never set it. Not tested through a window: making it happen takes an invitation written
by hand.

`scripts/e2e/two-instances.mjs` on the development pages with the stand-in players after both
changes: 27 of 27 steps in 69 s (docs/evidence/e2e/dev-sim-sign-in.json). The stand-in run
has no sign-in, so it shows that the rest still works and nothing about sign-in.

State left behind on the development machine: the development server and two test windows
started and ended, the server by its process id. The run opened the tray menus at the pointer.

## 2026-12-12: the license texts in the app

The release carries `THIRD-PARTY-NOTICES.txt` beside the installer and inside it. The app had
no way to show it. Settings, About now names the license and has "Show licenses", which shows
the file in place of the settings. The shell's `license_notices` reads it from the program's
resource folder, takes no argument and refuses a file over 4 MB. A development build also
looks where `scripts/notices/build.mjs` writes. A copy without the file, such as the program
without an installer, gets a sentence that says where the file is.

Checked on one debug window with the stand-in players: the command returned 431,226
characters from the locally built file, the view showed them, and it was looked at in a
picture of the page. The first picture showed the view opened at the scroll position of the
settings, which is fixed. Not tested: the installed program, where the file comes from the
resource folder.

State left behind on the development machine: the development server and one test window
started and ended by their process ids.

## 2026-12-12: the owner's reading of the Spotify dashboard, and signing

By the owner's word, read from the Spotify dashboard and changing nothing there: the redirect
address `http://127.0.0.1:43117/callback` is saved for the app "Orca", and its user list holds
1 of 5 accounts, his own. The app is in Spotify's development mode, so a listener who is not on
that list can sign in and then gets refused by the catalog. A search that the service refuses
(a rejected token, or status 403) has its own sentence since the same day, and it names the
user list. That Spotify answers such a listener with 403 is from its documentation, not from a
run here.

Signing: the first identity check at Azure Artifact Signing failed on the address. The owner
corrected the billing address and made a second request. Its state has not been read back,
and there is no certificate profile, so nothing can be signed. Builds stay unsigned.

None of this was measured by a run in this repository. Still not done: a sign-in that comes
back, for either service.

## 2026-12-12: a copy of the release program for the owner's sign-ins

The owner asked for Orca on the taskbar of the development machine, so that he can open it
and sign in himself. Windows offers a program no way to pin to the taskbar: the actions it
lists for a program file hold "Pin to Start" and nothing for the taskbar. That was left as it
is. Instead:

- The release program was built locally at `824bea5` with both client ids set
  (`pnpm -C apps/desktop tauri build --no-bundle --config src-tauri/tauri.release.conf.json
  -- --locked`). Each id is found once in the program file.
- A copy lies in `%LOCALAPPDATA%\orca-dev\app` as `Orca.exe`, with the license file beside
  it. No installer ran, and the `orca` link scheme is not in the registry, before or after.
- Two shortcuts point at it: one on the Desktop and one in the Start menu's program list.

Checked: the copy was started once by `scripts/probes/window-capture.ps1`. The picture shows
the home screen with Spotify connected and version 0.1.0, and no Orca process was left. Not
checked: the settings of that copy, a sign-in, a Pod. It is the first time the release
program ran on this machine outside the release workflow's own checks.

The copy is not a release: it is unsigned, built on the development machine, and it goes
stale with the next commit. It uses Orca's real data folder and the real entries in the
Windows Credential Manager.

## 2026-12-12: the owner signed in, and an installer for a second PC

The owner signed in to Spotify and to TIDAL in the local copy of the release program. Read
here: `cmdkey /list` names an entry for each service under "Orca". The code writes that
entry only after the service has traded the code for a sign-in with a refresh token
(`finish` in `crates/catalog/src/token.rs`), so both trades worked, TIDAL's without a client
secret. Nothing else about the sign-ins was measured. No search has been made on either.

A check for that exists now and has not run: `live_search_on_the_kept_sign_in` in
`crates/app/src/accounts.rs`, ignored by default. It makes one search on each kept
sign-in and prints the count and the first title. It waits for a moment in which no Orca
runs: a service may hand out a new sign-in when the kept one is used, and a running copy
would then hold one that no longer works.

The owner asked for a build that a friend can install on her own PC, to join a Pod on Spotify
that he hosts on TIDAL, and said not to publish or send anything. Done on the development
machine at `bd6e4d7`:

- `node scripts/notices/build.mjs`, then `pnpm -C apps/desktop tauri build --config
  src-tauri/tauri.release.conf.json -- --locked` with both client ids set.
- The installer is 5,096,483 bytes. Unpacked with 7-Zip into a scratch folder and not run:
  it holds the program and the license file, and the program differs from
  `target/release/orca.exe` in 3 bytes, the package mark the bundler writes. `installer.nsi`
  has the install mode `currentUser` and no WebView2 download.
- A copy lies in a folder in the owner's Downloads, under a name with the commit in it, with
  a page of instructions and the SHA-256. Nothing was uploaded, published or sent, and the
  draft release is untouched.

It is unsigned, and the page says what Windows shows for that. It carries the version 0.1.0
like the draft, and is newer than the draft. Not tested: the installer run on any PC, a Pod
between two PCs, any call to Spotify's catalog, a free Spotify account. The friend's Spotify
account has to be on the user list of Orca's Spotify app first.

## 2026-12-12: signing, by the owner's notes

The owner's notes say the second identity check at Azure Artifact Signing passed and a Public
Trust certificate profile is active. Not read back from here: the Azure command line is not on
the development machine. No build is signed. What is missing is a tool and a sign-in to sign
with on the development machine, or an identity for the release workflow plus a signing step
there, and a change to the check in `release.yml` that fails when a file is signed. The
installer made for a second PC today is unsigned.

## 2026-12-12: the owner's first Pod on TIDAL, and the album walk

The owner hosted a Pod on TIDAL and picked a track far down its album. He watched TIDAL skip
through the album to reach it and said that this does not work for him. It is the load the
adapter was built with: the desktop app starts the album from its first item for
`tidal://track/<id>?play=true`, and the adapter presses `next` until it is on the track
(docs/research/provider-capabilities.md). Those link measurements were taken while TIDAL played
previews only on this machine. It plays whole tracks now, and they have not been taken again.

He asked whether Orca can call what the play button in TIDAL calls. That means attaching to the
client or automating its window, which decision 0002 rules out. Not done.

Looked up, not run:

- The share page of a track (`https://tidal.com/track/<id>/u`) carries the app link
  `tidal://track/<id>`, the form the adapter already uses.
- TIDAL's catalog API lists one external link for a track and for its album, of the type
  `TIDAL_SHARING` (read with development credentials for one track). No autoplay link.
- The API reference lets an app create a playlist as `PUBLIC` or `UNLISTED`, not as private.
  The research note that called the playlist route "private" was wrong on that point.

`scripts/probes/tidal-playlist-probe.ps1` is the check for the playlist route: sign in with the
playlist scopes, make an unlisted playlist with one track, open its link, swap the track, open
the link again, delete the playlist. It has not run. It needs the owner at his browser and a
minute of his TIDAL.

## 2026-12-12: first signed trial build

The release workflow got a signing path at `db14eff` on the branch `trial/signing`
(docs/RELEASING.md). Made in Azure for it, in the resource group of the signing account: the
user-assigned identity `orca-github-signing`, a federated credential on it for the `signing`
environment of this repository, and the role Artifact Signing Certificate Profile Signer on
`orca-app-signing`. The owner set the repository variables `ORCA_SIGNING_CLIENT_ID` and
`ORCA_SIGNING_TENANT_ID` and started the workflow on that branch, without a tag.

Run 49043237439, from 2026-12-13 00:00 UTC to 00:12 UTC:

- `build` passed. The sign-in to Azure passed, so the credential's subject is the one GitHub
  issues for this repository. The signing client 1.0.151 matched its hash. It asks for .NET 10,
  and the machine had 10.0.8, 10.0.11 and 10.0.15, and signtool from the Windows SDK
  10.0.26100.0. Signed, each at the first try: the program for the installer, five NSIS plugins,
  the uninstaller, the installer, and the portable program in its own step.
- `verify` passed on a second machine. The three sums hold. The installer (5,171,192 bytes) and
  the portable program (17,188,112 bytes) have the signature status Valid, a timestamp and one
  signer. After a silent install `orca.exe` and `uninstall.exe` have the status Valid and the
  installer's signer, and the installed program is the portable one apart from the package mark
  and what signing adds. The program started and stayed up, and the silent uninstall removed it.
- `draft` was skipped, as for every build without a tag.

The artifact `orca-v0.1.0-db14eff` is kept until 2027-01-12. Its programs carry the version
0.1.0 like the draft release, whose files are older and unsigned.

The change is on `main` as `82414ac`, after `b7039c7`, which came in while the trial ran. No
build has been made from `main` since.

Not tested: Smart App Control or SmartScreen on any PC with these files, a signed build from a
tag and its draft, a build with `ORCA_SIGNING_CLIENT_ID` removed since this change, and a
signature that needs a second try.

## 2026-12-12: the owner changes the rule, and Orca loads tracks through the players' pages

The entry above on the album walk ended with "Not done": attaching to a player was ruled out by
decision 0002. The owner was told what attaching costs and answered: "You can change orca's rule
in order to create a better app. Attach to the client, for both Spotify AND TIDAL." Decision
0007 records it and says what stays as it was.

Built on the branch `attach-players`:

- `crates/players/src/attach`: a small client for the debugging port (HTTP and WebSocket on the
  loopback address, written by hand, no new crate), and one script per player. TIDAL's sets the
  play queue to one track and seeks. Spotify's marks the player's own play call as initially
  paused.
- The load in `crates/players/src/win/player.rs` asks the page first and takes the link when
  the player has no port or the page cannot do it.
- `launch` starts a player's program with the argument, through a call that hands the player
  none of Orca's open files, and `restart` closes a running player and starts it that way. The
  music player choice shows "Restart TIDAL" or "Restart Spotify" for a player that runs without
  the port, with the reason.

Measured with `live load`, `live restart` and `live attached` of
`crates/players/examples/live.rs` on the development machine; the table is in
docs/research/provider-capabilities.md. TIDAL: 800, 536, 464 and 148 ms for four loads through
the page. Spotify: 734 ms for one. Nothing audible in any of them. One fault found on the way:
TIDAL left the length of the track before in the media controls, the adapter rejected its own
load and took the link (7.3 s and 7.0 s). The adapter now takes the length from the page.

The first start of a player through Rust's own process call kept the pipe of the test that
started it open for as long as the player ran. The start now goes through `CreateProcessW` with
no inherited handles (`start_program` in `crates/players/src/win/raw.rs`).

Done to the owner's machine for this: TIDAL was closed and started again three times and now
runs with its port, Spotify was started with its port, and both loaded other tracks for a few
seconds at their lowest volume. Their volumes were put back, and TIDAL holds the track it held
before, paused near its end.

Not tested: a Pod in the app on this route, the restart button in a real window, a Spotify from
the Microsoft Store, an advertisement in Spotify, and a second PC.

## 2026-12-12: "Check for updates", and a release that is the program alone

The owner asked for a button in the settings that downloads and installs the newest version,
and for version 1 as a signed release of `Orca.exe` alone, with the notes "Initial Release".
Decision 0008 has what was decided and what it costs.

- `crates/update` reads the update list, holds a download to GitHub's hosts, checks the update
  key's signature over the program, its name and its version, and replaces the running program
  by renaming. Its five tests: only a newer version is an offer, a program address outside the
  release is refused, the signature holds for its bytes, key and version only, requests stay
  on the release hosts, and the new program takes the place of the old. The signature in
  `crates/update/fixtures` was made with a key that was thrown away afterwards.
- The shell has `update_check` and `update_install`. The second is refused during a Pod and in
  a debug build. The settings show the button, what was found and why something failed.
- `release.yml` signs `Orca.exe` with the update key after the Authenticode signature, writes
  `latest.json`, and makes a draft of the program, the list, the notices and the sums. The
  installer is built and tried as before and stays with the run. The notes are the tag's file
  and nothing more.
- The update key was made on the development machine with `tauri signer generate`. Its private
  half and password are in the owner's vault and in the `signing` environment as
  `ORCA_UPDATE_KEY` and `ORCA_UPDATE_KEY_PASSWORD`, and nowhere in the repository.
- The version is 1.0.0. The directive asks for an installer in every release, prereleases
  during development and no stable version before the required functions are verified. The
  owner asked for this release in these words, so it is made as asked, and PROJECT_STATE.md
  keeps saying what is not verified.

Tried on the development machine: the workflow's signing and list lines with the test key, and
the five tests. Not tried: the workflow itself, and an update from one published version to
the next.

## 2026-12-13: a Pod between two computers, timed on both sides

The owner asked for both computers to be used to see when each player syncs and why it is not
faster. `scripts/e2e/two-machines.mjs` drives a host's copy on the development machine and a
guest's copy on a second computer through their debugging ports, the far one through an SSH
forward, and writes for each step when each side first showed it. The record is
docs/evidence/e2e/two-machines.md with three result files.

What it found, and what was changed:

- A track loaded through TIDAL's page was skipped: the adapter answered the load with the
  page's length and went on reporting the old track's. Fixed in the players crate, with the
  stale position that TIDAL leaves behind after such a load.
- One learned start delay was wrong for each kind of start in turn. The follower keeps two now,
  and a start that joins a running track is not learned from. The shell's starting guesses
  come from the three files.
- In the last file the only move of a player in the whole Pod was the one after the guest
  joined the track that ran.

Decisions and limits:

- The guest's copy had no sign-in (`ORCA_DEV_ACCOUNTS=off`, so that it could not sign the
  installed copy on that computer out), and the script named its tracks. A signed-in guest was
  not measured.
- The second computer has Smart App Control on, and it refused the later unsigned debug
  builds. The owner allowed the setting to be changed. It was turned off for the last two
  files and on again afterwards, and the same build was then refused again. The test copy, its
  two scheduled tasks and its folder were removed, and both players were put back on the track,
  position and volume they had.
- Nothing about that computer or its owner is in the repository. The script takes ports, and
  the forward is set up outside it.
- TIDAL's first-start guess was set to 330 ms after the last file. No Pod has run with it.
- Not looked into: why a new Pod shows its code 6.4 s after the request.

## 2026-12-13: the players' own catalogs

The owner, 2026-12-12: "attach it to tidal and spotify so it uses their searches, their
catalogues, their everything." Decision 0009 records what was built and its limits.

What was done:

- Looked at both players' pages through their debugging ports on the development machine.
  TIDAL 2.48.0 keeps its search in the same store that loads a track: the action
  `search/SEARCH_FOR` fills a track list in `content.trackLists`, and the entries in
  `content.mediaItems` carry title, artists, album, length, ISRC and the cover's name.
  Spotify 1.3.13 has a catalog function among its services (`GraphQLLoader`), called with the
  name of a question and a code that belongs to the app's version. The codes for `searchTracks`
  and `getTrack` stand in the app's own script files.
- Two scripts in `crates/players/src/attach` ask those, `lookup` in the same module runs them,
  `PageCatalog` in the catalog crate checks the rows, and `Chain` asks the page before the web
  API. The shell builds one chain per service.
- A lookup whose catalog could not be asked is no longer remembered as a failure.
- Measured with no sign-in and no development credentials (`live_players_catalogs`): a TIDAL
  hit found on Spotify by ISRC in 681 ms, a Spotify hit found on TIDAL by text in 187 ms. The
  table is in docs/research/provider-capabilities.md.

Decisions and limits:

- Orca reads no token and sends no request to a private address itself. The player sends its
  own search request. That is a wider use of the port than decision 0007 allowed, and CLAUDE.md
  says so now.
- Play, pause, seek, volume and watching the player were left on the Windows media controls.
- Spotify's script ran on one install, which carries a theme tool that rewrites the app's
  script files. An untouched install and a Spotify from the Microsoft Store were not run.
- No Pod was driven with the new lookup in a window. The check above calls the same code the
  window calls.
- The work landed after the tag `v1.0.0` and is not in that release.

## 2026-12-13: version 1, and the invitation host

The owner, 2026-12-12: "Where is my version 1? Also, use hostname orca.watchthelight.org."

What was done:

- `main` went forward to `5ccc4f3` (pull requests #26 and #27) and the tag `v1.0.0` was pushed
  there. Run 49052439031 built and signed `Orca.exe` and left a draft. The draft's files were
  read on the development machine (sums, Authenticode, update signature, attestation), the
  release was published, and the update example then found and fetched it from the published
  address. The record is in docs/evidence/release/README.md.
- "Copy link" now gives `https://orca.watchthelight.org/join#<ticket>`
  (`apps/desktop/src/lib/invite.ts`). The page for that address is in `services/invite-page`,
  with a workflow that publishes it through GitHub Pages when it is started by hand.
- A release program writes the `orca:` scheme into the registry of the person who runs it
  (`crates/app/src/scheme.rs`), because version 1 has no installer.
- Decision 0010 records the host, what it can see and what it could do.

Decisions and limits:

- The release went out as `1.0.0` without the checks the directive wants before that number.
  The owner asked for it by name. PROJECT_STATE.md lists what was not shown.
- "auto updating" was read as: the program can replace itself from its settings. Nothing
  checks for a new version by itself (decision 0008).
- The network records were not taken again before the tag. The owner's copy of Orca ran, and
  one copy runs at a time.
- The DNS record and the page's first publication were not done. The owner named the host and
  did not say either of those, and the key for his DNS zone was not given for this project.
- The page was not opened in a browser, and the registry write was not run: a development
  build does not write, and no release program was started on the development machine.

## 2026-12-13: the Pod code comes sooner

The two-computer record left open why a new Pod shows its code 6.4 s after the request. The
Pod endpoint waited for its relay, and the code's doorbell endpoint then did the same. The
listener now draws the first code when the Pod endpoint is bound, and `open_code` takes it.
A code drawn ahead is kept ten minutes, and closing the listener closes its endpoint.
Measured with `crates/transport/tests/live_relay.rs`, one run before and one after: the code
followed the Pod endpoint after 3.26 s before, and at once after
(docs/evidence/e2e/two-machines.md). Also in this push: a pasted link of a service whose
catalog cannot be asked is passed on as a link again, as before decision 0009.

The first form of that change drew a code ahead on every listener, with or without relays. One
pre-commit run then had one failing test in `crates/transport/tests/iroh_loopback.rs`. Its
name was not kept, and eight later runs of that file and two of the whole suite passed. The
form that landed draws ahead only where relays are in use, so the loopback tests run the code
they ran before.

Issues #2, #3, #7 and #8 were closed as done, each with the reason, and #6 got the host name.

## 2026-12-13: WebRTC out of the pages (#24)

Pull request #28 is in `main` (players' catalogs, HTTPS links, the earlier Pod code). Then
issue #24. A new probe, `scripts/probes/webrtc-leave.mjs`, has the page send through a peer
connection to ports on the loopback address. Packets arrived, from the page and from frames it
made. `webrtc 'block'` in the policy and two browser arguments changed nothing, each measured.
What works: the shell sets `RTCPeerConnection` to nothing in every frame before any script.
Records in docs/evidence/network (`webrtc-before.txt`, `webrtc.txt`). Not shown: TCP through a
TURN server, and the embedded and release builds.

## 2026-12-13: live Pods on the players' own catalogs, and three faults

Two live Pods on one computer passed all 27 steps with the players' own catalogs, one with TIDAL
hosting and one with Spotify hosting (docs/evidence/e2e/README.md, "The players' own catalogs,
live"). Five runs failed before that and one was stopped by the owner. What they showed:

- Spotify shows one track with two lengths, a millisecond apart, before and after it plays.
  The Pod skipped the track. Fixed in the Windows player: a loaded track keeps the length it
  landed with.
- TIDAL applies a position given while paused to the next track that plays. The first
  failure of the night came from a seek of mine on the paused player before the run. Fixed in
  the load script for the case Orca itself can cause.
- TIDAL 2.48 plays from `TIDALPlayer.exe` and writes its own level into the mixer at every
  load. Volume, and the mute during a load, did not reach it. Both fixed.

A development build now prints why the Pod changes track and what a player asked of it. That
line is what named the Spotify fault after four runs of guessing.

The owner asked for the tests to be muted ("Mute testing please keep it quiet"). The script and
CLAUDE.md say so now. During the first tests of the night TIDAL played for about 13 s at its
own level and not at 1 percent, because the level set from outside did not hold. The players
were put back on the tracks and positions they had, and Spotify's volume. TIDAL's level in the
mixer is the one TIDAL wrote itself.

## 2026-12-13: the invitation page is online

The owner answered the question about the DNS record with "All keys are in Watchthelight MCP".
With his Cloudflare key from the vault: a CNAME `orca` to `watchthelight.github.io` in the
`watchthelight.org` zone, DNS only, as `labs` is done. In the repository: Pages with the
workflow as its source, the custom domain, the first run of `invite page`, HTTPS enforced once
the certificate was there. `https://orca.watchthelight.org/join` answers 200, `http://` is sent
on to `https://`, and an address without a ticket shows "Invalid link" with no console
message (one look in a browser). The page's download line points at the newest release, which
is still `v1.0.0`: that one neither registers the scheme nor copies an HTTPS link. Issue #6
is done except for a click on a real link.

## 2026-12-13: the players' own controls (decision 0011)

The owner answered "3: move them." to the question whether play, pause, seek and volume should
go through the players' own pages. Two scripts, `tidal-control.js` and `spotify-control.js`,
press the app's own controls and read its volume. The program asks the page first and falls
back to the media controls and the mixer for a press the page cannot do. A refused connection
is remembered for 15 s, a slow or refusing page only for that press. Volume moves go one at a
time with the newest level, so a drag ends where it was let go.

One run on each player went through the page (`live press`, numbers in decision 0011 and in
docs/research/provider-capabilities.md). It was heard in the room although the mixer read both
players muted. The owner said "STOP TESTING OUT LOUD", and no player was made to play since.
The example now turns the player's own volume to 0 through its page first and stops unless 0
reads back, and `app-audio.ps1 -AllDevices` mutes a player on every playback device. A read of
both players with it found Spotify's one session muted on one device and no session of
TIDALPlayer; the cause of the sound is still not known. CLAUDE.md now says no test makes a
player play unless the owner asks for that run.

## 2026-12-13: friends deployed, and a live TIDAL like

On the owner's word ("Yes, deploy the report service changes"), migration 0003 went onto the
`orca-usage` database and the Worker with the friends routes onto api.orca.watchthelight.org
(version 6e54fb25). `services/reports/test/friends.mjs` and the example
`cargo run -p orca-friends --example against_service` both passed against the live address with
made-up people, and the five new tables were empty afterwards.

The owner checked that TIDAL's dashboard allows the library scopes, and the TIDAL sign-in asks
for them since f8085a4. Live TIDAL like, Passed live: build f8085a4 on the owner's computer; he
signed in to TIDAL again and `library_state` went from `sign_in_again: true` to `false`.
`library_find` found "Blind Spots" by C418 (TIDAL 488529273), `library_liked` read it as not
liked, and one press on the heart (lab wish `like=`, so nothing played) filled it; `library_liked`
then read it as liked, and the owner saw it in his TIDAL collection and kept it. The run showed
the artist and the heart centered under a left-aligned title, fixed in 2e3fa50. A Spotify like
is Not tested; it passed later the same day, below.

## 2026-12-13: Spotify through its own app (decision 0015)

On the owner's word, Spotify's library, likes, search, artist pages and the profile picture go
through the Spotify app Orca started, and Orca has no Spotify sign-in any more. Checked live with
sign-ins off in a test copy of the build at bc352dd, Spotify 1.3.13, nothing playing:
`library_playlists` (130 playlists, folders opened), `library_albums`, Liked Songs, a playlist's
and an album's tracks, `library_find`, `library_artist` and the account picture all answered.
Spotify like, Passed live: "Blind Spots" by C418 liked through the heart and read back; the owner
kept it. Spotify add to playlist, Passed live: on the owner's word, the same track added to his
playlist "masterpieces" through `library_add`; 49 tracks before, 50 after, the new one last.

## 2026-12-13: search and library screens against the real TIDAL account

The Add tracks panel in the lab (`reach=tidal`), test copy of the build at edfc5b1 plus the two
fixes below, signed in to the owner's TIDAL account, nothing playing. Search for "C418 Blind
Spots" gave tracks, artists and albums, with "Blind Spots" by C418 marked liked. Your library:
Liked Songs (one track, "Blind Spots"), no playlists and no saved albums; the raw commands
`library_playlists` and `library_albums` answered the same. The C418 artist page gave 10 popular
tracks and 20 albums. "Minecraft - Volume Alpha" opened with 20 of its 24 tracks.
Two faults found and fixed. Add all added only the 20 tracks on show: TIDAL sends an album 20 at
a time, and Add all now reads the list to its end first (24 added, the lab queue went from 5 to
29). Albums and artists in TIDAL search had no pictures: the search now includes
`albums.coverArt` and `artists.profileArt` (10 of 10 albums and 10 of 10 artists with a picture).
Opening a TIDAL playlist, Passed live later the same day, after the owner made one ("test", 5
tracks): Your library listed it with its cover and count, it opened with its 5 tracks in order,
and Add all added the 5 (the lab queue went from 5 to 10, the new ones last).

## 2026-12-14: Add tracks in a real Pod, and TIDAL add to playlist

TIDAL add to playlist, Passed live: on the owner's word, "Sweden" by C418 was added to his TIDAL
playlist "test" through the Add to playlist menu of a search row ("Added to test"); read back
through `library_tracks`, 5 tracks before, 6 after, the new one last.

Add tracks in a real Pod, Passed live: `scripts/e2e/add-tracks-pod.mjs`, two debug copies on one
computer, host on Spotify (sign-ins off, through the app), guest on TIDAL (its sign-in), both
players at their own volume 0 and TIDAL muted. The host searched "C418 Blind Spots" (tracks,
artists and albums; the heart read as liked), added it, and opened the playlist "masterpieces"
(50 tracks on the first page). The guest opened the playlist "test" and added all 6, then opened
C418 from search and added "Wet Hands". Both queues held the same 8 tracks in the same order;
every track was found for both players except "GAUNA SPORT X Under your Spell" by IzNxls, which
Spotify does not have, and each side said so. The record is target/e2e/add-tracks/result.json.

One fault found: pausing right after the Pod starts made the host's Spotify show "The player did
not answer in time" (2 of 7 runs with `--pause-early`). The log line added for it said Spotify
had loaded the track through its page, paused, and published no position at all, so a seek to 0
waited 2.5 s for a read-back that never came. A seek the page did, on a paused player that
publishes no position, now counts as done, as TIDAL's already did. Afterwards: 0 such faults in
11 runs (10 with `--pause-early`); one of them failed on the script typing into a field that was
drawn again, which the script now checks.

## 2026-12-14: WebView2 for Windows 10

On the owner's word for 1.5.0, the installer's WebView2 step is `embedBootstrapper` in place of
`skip`. A local release build (`pnpm -C apps/desktop tauri build --bundles nsis`) gave a 7.11 MiB
installer; the script asks for that mode with `/silent`, no minimum version, an install for the
current user, and the bootstrapper the bundler fetched at build time from
`go.microsoft.com/fwlink/p/?LinkId=2124703`, signed by Microsoft Corporation (status Valid). The
installer reads the runtime's version for the machine and for the account and skips the step
when either is there, and on an update. The release workflow now fails unless the mode is exactly
this and the bootstrapper's signature is Microsoft's. A Windows 10 PC without the runtime is Not
tested.

## 2026-12-25: correction storms

Review and simulation of the sync path after an evening with 24 corrections in one Pod. The
faults, the fixes and the numbers before and after are in PROJECT_STATE.md under "Correction
storms". Ran `cargo test -p orca-sync -p orca-session -p orca-players -p orca-engine` and the
stress run with 24 seeds. No player was started, loaded or moved. Status: Passed simulation.

## 2026-12-25: YouTube Music as a real host

Live runs on the owner's word, silent and minimized, with a simulated guest. What passed, the
three faults they showed and the fixes are in PROJECT_STATE.md under "YouTube Music live run".
Status: Passed live for the runs named there, Passed simulation for the rest.
