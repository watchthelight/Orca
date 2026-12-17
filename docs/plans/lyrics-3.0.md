<!-- <wtl> project: orca | file: docs/plans/lyrics-3.0.md | author: watchthelight </wtl> -->
# Synced lyrics for 3.0.0: where the work stands

The decision is docs/decisions/0026-synced-lyrics-from-lrclib.md. This note is only the state
of the work, so that whoever takes it over knows what is done. Branch `v3-lyrics`, which stands
on `native-ui-window`.

## Status

Done (each part has tests that pass):

- `crates/lyrics`: LRC parsing, the line at a position, the position carried forward, the
  LRCLIB queries and how an answer is read.
- `crates/app/src/lyrics.rs`: the lookup (`get`, then `search`), the memory cache, the switch
  kept in `lyrics.json`, `Retry-After`, `Event::Lyrics`, `App::lyrics_state` and
  `App::lyrics_set`. Off sends nothing (a counting stand-in service proves it).
- `crates/interface/src/screens/pod/lyrics.rs`: the panel, with the button in the Pod's controls
  (`Pod.lyrics`), the laboratory states `lyrics-on`, `lyrics-loading`, `lyrics-none` and
  `lyrics-off`, and `crates/interface/tests/lyrics.rs`.
- `apps/native/src/lyrics.rs` and the lines in `scenes.rs` and `shell.rs`: the panel in the
  window, the switch, Escape, the move of the list. Compiles, clippy clean, no test of its own.
- The decision record, the privacy policy, the threat model row, the network README note.

Next:

- Take the network records again with the switch off and on (docs/evidence/network/README.md).
- Run the native program once, with the simulated player and a stand-in for the service, and
  look at the panel in a window (nothing was opened for this work).
- A lyrics row in Settings, Privacy, if the owner wants one.
- `scripts/ab`: nothing to lay over, 2.5.6 has no lyrics panel.

Open for the owner (decision 0026, "For the owner"): the quiet line for a track with no
lyrics, the first artist only, a registered application id at lrclib.net, a Settings row.

Known: the shared build directory of several agents mixes up the workspace crates of different
worktrees. A gate run that fails on code this branch does not have is that, not the branch.
