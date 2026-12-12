<!-- <wtl> project: orca | file: CHANGELOG.md | author: watchthelight </wtl> -->
# Changelog

Notable changes per release. Versions follow semantic versioning once the first prerelease exists.
Protocol-breaking changes are called out under their own heading.

## Unreleased

### Added

- MIT license.
- Repository scaffolding: lint gate (secret scan, header check, prose and ASCII lint), git hooks,
  CI for the gate.
- The directive Orca is built from, verbatim, under `docs/prompts/`.
- Research notes: Attune, provider interfaces and terms, the provider capability matrix from live
  probes, the visual references, continuous corners, NotchPixel.
- Probe scripts for the real players: TIDAL catalog API, system media controls, link-scheme loading,
  per-application volume.
- Decision records 0001 to 0004, the architecture baseline, the security policy, licensing notes.
- Decision records 0005 and 0006 and the design pages for transport, invitations, protocol,
  queue, engine contracts and synchronization under `docs/architecture/`.
- The engine crates: protocol, queue, sync, transport, players, catalog, session and engine.
- The app shell: loading window, home and settings screens, player presence.
- Creating and joining a Pod in the app: the name, join and waiting screens, the Pod screen
  with the shared queue, playback controls for both listeners, the instrument strip and the
  sync panel, the tray icon, and the question before quitting an active Pod.
- A script that drives two Orca windows through a whole Pod, with simulated or real players
  (`scripts/e2e/two-instances.mjs`), and the record of its runs under `docs/evidence/e2e/`.
- A page server for that script that puts the built interface under the release program's
  content security policy (`scripts/e2e/serve-bundle.mjs`). The script then fails a run in which
  the policy blocked anything.
- The threat model (`docs/architecture/threat-model.md`), the measurements of what Orca and the
  browser under it connect to (`docs/evidence/network/`), and the probes that made them
  (`scripts/probes/`).

### Fixed

- A seek on the Spotify side was aimed with too short a lead. Spotify reports a seek twice, and
  by the second report a seek takes 113 to 240 ms. The lead for Spotify now starts at 180 ms and
  is learned from every seek.
- A track change was sometimes called the wrong track, because Spotify shows the new title
  with the old length for a moment. The load now waits a second and a half before it decides.
- A player stayed muted in the Windows volume mixer when Orca was ended while a track loaded.
  The next start of Orca takes that mute off.
- A queue row stayed dimmed when its drag lost the pointer, as it does when another window comes
  to the front. The drag now ends and nothing is moved.

### Security

- The windows load their pages from https addresses. With Tauri's default address, a question
  from a page to the shell that was under way while the main window closed went in clear text to
  port 80 of the same computer.
- The browser under the pages is started so that it finds no address for any name, asks for no
  proxy, fetches no configuration and updates no components from Microsoft's servers. One
  connection of the WebView2 runtime, to `substrate.office.com`, could not be stopped.
- A window stays on the pages that came with the build. A page that asked to go to another site
  used to be taken there.
- The transport library's check for a login page in the way, a request to a relay over plain
  http, is off.
- The diagnostics export no longer holds the length of the playing track.

### Provider compatibility

Nothing ships yet. Spotify hosting TIDAL and TIDAL hosting Spotify each passed a whole Pod on one
machine, by the positions the players report. Spotify with Spotify and TIDAL with TIDAL are not
tested. What the probes measured is in docs/research/provider-capabilities.md.
