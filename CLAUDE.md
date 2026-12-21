<!-- <wtl> project: orca | file: CLAUDE.md | author: watchthelight </wtl> -->

# Orca repo rules for Claude Code sessions

Read PROJECT_STATE.md first: it says which gate is open, what is done and what comes next. The
directive at docs/prompts/orca-directive.md is the source of every requirement. Read the section that
covers the work at hand before changing anything, and quote it when a requirement is in doubt.

## Keep main current

Start each task from a fresh `origin/main`. Push each green commit and
open a pull request to `main`. Resolve conflicts with other contributors,
run CI and merge the reviewed work. Fetch again and verify that the
result is on `origin/main` before reporting completion. If review or CI
is pending, give the pull request link and the outstanding check.
Do not start another audit from an unmerged branch.

Release only with the owner's approval. Tag the tested commit on
`origin/main`. Include audit evidence, TODO updates and post-release
records in the same workflow. Keep the linked GitHub issues current.

## Identity and commits

- Author is `watchthelight <admin@watchthelight.org>`, set locally in this clone. Check
  `git config user.email` before the first commit of a session.
- Subjects are lowercase `area: what changed`, under 72 characters, no trailing period. Small
  commits, pushed after every green pre-commit run. Never force-push, never `--no-verify`, never
  amend a pushed commit.
- No trailers: no co-author lines, no lines saying a tool wrote the code, no AI attribution in
  commits, PR bodies, issues or files.
- Commit prompts, probes and design notes too. The project is open-core: the one closed part is
  the player attach layer under `crates/players/src/attach/` (real scripts in the private
  Orca-attach repository; the public repo carries placeholders). Everything else is in the open.

## Text

- Plain ASCII everywhere. No em or en dashes, no unicode arrows, no curly quotes, no emoji.
- Every text file carries `<wtl> project: orca | file: <its path> | author: watchthelight </wtl>` in a
  comment near the top. `scripts/check_headers.py` enforces it.
- Prose must pass `scripts/slop_lint.py`. The phrases listed in that script are banned.
- A session is a Pod. Never a jam, party, room or lobby, in code, strings or docs.

## Honesty rules from the directive

- Never record a result that was not measured. Every number in the docs names the script or test
  that produced it.
- A simulated provider is never reported as a live integration. Status words are fixed: Passed live,
  Passed simulation, Partially supported, Not tested, Failed, Unsupported through permitted
  interfaces.
- Telemetry shown in the interface comes from instrumentation. No invented or animated numbers.
- A control that cannot work is disabled and says why. No control fails silently.

## Providers

- Spotify and TIDAL are driven through the Windows media controls, the players' registered link
  schemes, the Core Audio session API and the providers' official web APIs
  (docs/decisions/0002-published-interfaces-only.md). One thing more, on the owner's word of
  2026-12-12: Orca starts the players with a debugging port on the loopback address and asks the
  player's own page to load an exact track (docs/decisions/0007-attach-to-the-players.md) and,
  on his word of the same day, to search the player's own catalog and read one track's details
  (docs/decisions/0009-the-players-own-catalogs.md) and, on his word of 2026-12-13 ("3: move
  them."), to press the player's own play, pause, seek and volume controls
  (docs/decisions/0011-the-players-own-controls.md). On his word of 2026-12-15 YouTube Music is a
  third player: Orca opens its page in a Microsoft Edge app window of its own, with its own
  profile and a debugging port, and does the same three things through that page, plus its mute,
  and closes only that browser to restart it (docs/decisions/0020-youtube-music-through-its-page.md).
  It never goes through the mixer or by the name `msedge.exe`, which the owner's own Edge
  shares. On his word of the same day Qobuz is a fourth player: Orca starts the Qobuz desktop
  app with a debugging port and does the same three things through its page, after handing the
  page its own table of modules, since the app keeps its functions inside its bundle. Its mute
  is the mixer's (docs/decisions/0021-qobuz-through-its-page.md). On his word of the same day
  Apple Music's web player is a fifth player, opened like YouTube Music's page in an Edge app
  window of Orca's with a profile of its own, which is kept so the listener stays signed in;
  for a player that is a web page the connection also asks the browser to treat the page as
  one on show while a track is loaded or started, since a browser holds back the sound of a
  hidden page (docs/decisions/0023-apple-music-through-its-page.md). On his word of 2026-12-16
  ("SoundCloud as a Pod service, attached to its web player like the others (no API)", repeated
  2026-12-17) SoundCloud's web player is a sixth player, opened the same way in an Edge app
  window of Orca's with a profile of its own that is kept, and no SoundCloud API or key is used.
  On his word of 2026-12-17 ("SoundCloud make the best decision for user easement", and "It can
  use any sort of debugging window for soundcloud it needs, as long as once someone is logged
  in, they stay logged in") its page may also open pages of SoundCloud's own site in frames
  nobody sees, in the same profile, for searches and to follow `on.soundcloud.com` share links;
  only a track's address and public record are read, and the profile is never cleared or made
  temporary (docs/decisions/0026-soundcloud-through-its-page.md). On the owner's word of
  2026-12-17 Liminal (liminaldid.com) has a
  window of its own in the same way: an Edge app window with a profile of Orca's, which the
  listener signs in to once, in the window, and a debugging port on the loopback address. Orca
  gives its page one small readable script (`TAP` in `crates/players/src/attach/liminal_window.rs`)
  that keeps the answers to the page's own requests for the member list and for who is
  fronting, and reads those back; no cookie, storage, header or token of the page is read, and
  Orca never sees the password (docs/decisions/0027-liminal-profile-sync.md). The port is used
  for those things and nothing else. No cookie, token or account
  detail is read through it, and Orca itself sends no request to a private address: the player
  asks its own service, as it does for its search field. A new use of the port needs the owner's word and a decision record first.
- No audio is captured, sent or stored, ever.
- Client secrets, tokens and refresh tokens never go into git, logs or the shipped app. Development
  secrets live in the watchthelight vault and in `%LOCALAPPDATA%\orca-dev` under DPAPI.
- No test, probe or example makes a player play, load a track or move on the owner's computer
  unless he asks for that run (his word of 2026-12-13: "STOP TESTING OUT LOUD"). A run he asks
  for: set the player's own volume to 0 through its page first, and mute both players with
  `scripts/probes/app-audio.ps1 -Mute on -AllDevices`. The mixer mute alone did not keep a run
  silent on 2026-12-13. Keep the test short, put the own volume, mute, track and position back,
  and minimize the player window again. TIDAL
  2.48 plays its sound from `TIDALPlayer.exe`: the probe wants `-ProcessName TIDALPlayer`, and
  the entry only exists once TIDAL has played. A volume set from outside does not hold in
  TIDAL, which writes its own level into the mixer at every track load. The mute holds.
  TIDAL also keeps a position it is given while paused and goes there on the next track that
  plays: put a position back with `live load ... <start_ms>`, not with a seek on a paused
  player.

## Limits on what a session may do

The repository is public since 2026-12-12, on the owner's instruction. Every push is a publication.
Look at a picture or a capture before committing it, and never work around the pre-commit gate.

Allowed without asking: anything reversible inside this repo, pushes, release drafts. Stop and ask
before: publishing a release, rewriting pushed history, deploying anything reachable from the
internet, changing DNS, spending money, using credentials that were not provided for Orca.

## Build notes

- On the development machine the user env var `CC` points at cl.exe, which breaks cc-rs. Run cargo
  with `env -u CC cargo ...` in Git Bash or `$env:CC = $null` in PowerShell. `scripts/precommit.py`
  drops it for its own child processes.
- GSMTC and Core Audio probes need Windows PowerShell 5.1 (`powershell.exe`), not PowerShell 7.
- `.research/` holds third-party clones for study. It is ignored by git. Nothing is copied out of
  it: Attune has no license, Liquify is AGPL-3.0 (docs/LICENSING.md).
- Window captures: a shell started by a session is not DPI aware and the display runs at 150
  percent. Size the bitmap by `GetDpiForWindow`, and pass 2 (render full content) to `PrintWindow`
  so WebView2 content is included.
- The taskbar on the development machine is drawn by NotchPixel, not by Explorer. It reads a
  program's icon from the program file and keeps the picture by path, so a rebuilt program
  keeps its old picture there until NotchPixel is restarted. A stale icon in that taskbar is
  not a fault in Orca.
- `target/debug/orca.exe` comes in two kinds. `cargo build -p orca-desktop` makes the development
  one, which loads its pages from port 1420. `pnpm -C apps/desktop tauri build --debug --no-bundle`
  writes the same path with the pages inside, at the addresses a release uses. A later test or
  clippy run can put the development one back. `scripts/probes/ipc-at-close.mjs` and
  `scripts/probes/leave-page.mjs` want the second kind.
- `scripts/e2e/serve-bundle.mjs` reads the content security policy when it starts. Restart it
  after a change to `tauri.conf.json`.
- One copy of Orca runs at a time, whatever the build: debug, release and installed programs
  share one name. A start while another copy runs hands its arguments over and ends with code 0,
  with no window. `ORCA_DEV_MANY=1` lets a debug build run next to others, and the end-to-end
  script and the page probes set it. `scripts/probes/open-link.mjs` takes it away, because the
  hand-over is what it measures. It wants the second kind of build and no other Orca running.
- `scripts/e2e/two-machines.mjs` times a Pod between copies on two computers through their
  debugging ports (`ORCA_DEV_DEBUG_PORT`, the far one through an SSH forward). It makes both
  players play: the volume rule above applies on both computers. A test copy next to a copy
  that is signed in runs with `ORCA_DEV_ACCOUNTS=off`, or its token refresh signs the other
  copy out. A computer with Smart App Control on can refuse an unsigned debug build.
- A window that is minimized or in the tray has a page that calls itself hidden, and its timers
  slow down. A probe that reads such a page waits longer, or brings the window back first.
- What the program connects to is on record in docs/evidence/network, and the README there says
  how to take the records again. `scripts/probes/webrtc-leave.mjs` shows whether a page can
  send through WebRTC: run it after a WebView2 runtime update and before a release. Take the
  records again after a change to `BROWSER_ARGUMENTS` in the shell, to
  the page addresses or to the transport's network settings, and before a release. A net log
  (`ORCA_DEV_NET_LOG`) and any file with network addresses in it stay outside the repository.
- `scripts/e2e/two-instances.mjs` needs the debug build and a page server on port 1420: the vite
  server, or `scripts/e2e/serve-bundle.mjs` for the built pages under the release policy (then
  pass `--policy-reports target/e2e/csp-reports.jsonl`). With `--players live` it makes Spotify
  and TIDAL play: the volume rule above applies.
- The same script opens the tray menu of each test window many times, through
  `scripts/probes/tray-menu.ps1`. The menu shows at the pointer for a moment and the test window
  takes the foreground, so a run disturbs whoever is typing on the machine. The probe posts
  window messages to the process it is given and to nothing else.
- `scripts/probes/window-state.ps1` reads how the window of one Orca process stands: size,
  scale, kept above others, edge to pull. It reads only, and only that process.
- Sign-in in Settings needs the client ids of Orca's apps: `ORCA_SPOTIFY_CLIENT_ID` and
  `ORCA_TIDAL_CLIENT_ID`, read when Orca starts, or else as they were when the shell was built.
  They are public values and still stay out of the repository: the vault has them, and the
  release workflow reads them from repository variables. A run with `ORCA_DEV_PLAYER=sim` has
  no sign-in and does not touch the Windows Credential Manager. Starting a sign-in opens a tab
  in the browser of whoever sits at the machine.
- The design laboratory (development pages only) shows the compact player in any Pod state:
  `ORCA_DEV_LAB="playing&compact=1"` with `ORCA_DEV_SIZE=360x160`. `ORCA_DEV_AT` is in the units
  of the display it lands on: on the display at 150 percent that begins at -2560, the pixel
  -2400,120 is asked for as -1600,80. A place on no display is dropped.
- After a change to how the cover behind the Pod screen is darkened or blurred, capture
  `ORCA_DEV_LAB="playing&art=<kind>"` at 1100 by 740 for the six kinds and run
  `scripts/probes/backdrop-contrast.py` on the captures. docs/design/visual-audit.md has the
  numbers to hold.
