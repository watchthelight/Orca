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
- The engine crates: protocol, queue, sync, transport, players, catalog and session. The app
  does not run them yet.
- The app shell: loading window, home and settings screens, player presence.

### Provider compatibility

Nothing ships yet. What the probes measured is in docs/research/provider-capabilities.md.
