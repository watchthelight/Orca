<!-- <wtl> project: orca | file: docs/evidence/links/README.md | author: watchthelight </wtl> -->

# An invitation link opened outside Orca

`open-link.txt` was written by `scripts/probes/open-link.mjs` on 2026-12-12 (the time in the file
is UTC). Windows starts the program that is registered for a link scheme with the address as an
argument, and the probe does the same without registering anything. It then reads Orca's own
window through the debugging port, which only a debug build opens.

The program was the debug build with the pages inside, at the addresses a release uses, with the
simulated player. Its lines say what held:

- A link given to the first start is in the code field of "Join a Pod", and no Pod was started.
- A second start with five arguments that are no invitation link changes nothing. Among them are
  a switch, a link with a query, and a link that closes its quote and adds a switch.
- A second start with a link ends by itself with code 0, and the field of the copy that runs
  holds that link. One copy runs.
- While the window hosts a Pod and is closed to the tray, a link brings it back with the question
  "End Pod?". Cancel keeps the Pod. "End Pod" ends it and puts the link in the code field.
- The page of a window in the tray calls itself hidden, and so does the page of a minimized
  window. It calls itself visible again when a second start or Windows brings the window back.

No Pod answers to the three addresses, and Join was never pressed, so nobody was asked to let
anyone in. Step 4 creates a Pod of its own, which reaches the relay and the lookup service as
every Pod does.

Not tried here:

- The registration itself. This machine has no installed Orca, and the probe writes nothing to
  the registry. The `verify` job of `.github/workflows/release.yml` installs on a runner and
  checks the registered command and a second start through Windows (docs/RELEASING.md).
- Whether Windows lets the window come to the front. A second start can pass that right on only
  when it has it, and a probe that runs in the background has not.
- A link clicked in a browser or a chat program, which ask in their own way before they hand a
  link to another program.
- A release build's window. Nothing can read it from outside, which is intended.

The first record, taken at commit `08dd146`, had the page of a window in the tray still calling
itself visible. The browser under a page hears nothing about the window around it, so the timer
that looks for the music players ran on in the tray. The shell now tells the page when its window
goes out of sight and when it is back (`page_seen` in `apps/desktop/src-tauri/src/lib.rs`), and
this record is from a build with that change.

To take the record again, with no copy of Orca running:

```sh
pnpm -C apps/desktop tauri build --debug --no-bundle
node scripts/probes/open-link.mjs --out docs/evidence/links/open-link.txt \
  --note "debug build with the pages inside, simulated player"
```
