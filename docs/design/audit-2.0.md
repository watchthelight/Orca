<!-- <wtl> project: orca | file: docs/design/audit-2.0.md | author: watchthelight </wtl> -->
# Audit of Orca 2.0 (Unreleased) against an outside review of a11b1b0

- Audited commit: `git rev-parse HEAD` gave `15fd4b0549ab9db1902c79811c6fac63193504c2` (branch main).
  The review was of a11b1b0 ("pods: eight seats, protocol minor 3"). HEAD is four commits later
  (03b3f71, 69f1ab4, b250ed1, 15fd4b0); each finding below was rechecked at HEAD.
- Files read: CLAUDE.md, PROJECT_STATE.md, CHANGELOG.md (Unreleased), docs/prompts/orca-directive.md
  (10.4, 12.2), docs/decisions 0013 and 0019.
- A second session was editing Settings, App.svelte and strings in the same clone during this audit.
  Line numbers into those files are from `git show HEAD:<path>` and match HEAD, not the working tree.
  The working tree also holds that session's new `apps/desktop/src/lib/settings.ts` (a place parser
  with a range kind). It was not audited here.
- Status words are the repo's fixed list. A "reproduction" is a test that ran in this audit, or a
  precise trace through source, and the entry says which. Nothing here ran against a real player,
  a real network or a Windows VM.

## How tests are marked

Tests that show a defect assert the correct behaviour and are marked so the suite stays green:
`it.fails` in vitest, `#[should_panic(expected = ...)]` in Rust. When a defect is fixed the mark
fails the run and tells the fixer to remove it.

## Ranked gaps

| # | Severity | Class | Status | Where | One line |
|---|----------|-------|--------|-------|----------|
| 1 | HIGH | broken | Failed | apps/desktop/src/lib/standing.ts:77-78 | "In sync" with zero or missing guest reports |
| 1b | HIGH | broken | Failed (trace only) | apps/desktop/src-tauri/src/tray.rs:104-108, 157-169 | tray reads one guest's presence and only this side's lock |
| 2 | HIGH | broken | Failed | crates/session/src/host.rs:498-500 and apps/desktop/src/pod/Queue.svelte:353-358 | a replacement guest inherits the credit of a track |
| 3 | TEST GAP | untested | Failed, then Passed simulation | apps/desktop/fixtures/pod/*.json | fixtures carry three seats of eight |
| 4 | MEDIUM | broken | Not tested (trace only) | apps/desktop/src/App.svelte:314-321, 347-358 | first-time listener loses the chosen host after naming |
| 5 | MEDIUM | missing | Failed against directive 12.2 | apps/desktop/src/pod/SyncPanel.svelte:140-205 | no live graphs, loss, recovery history |
| 6 | MEDIUM | broken | Failed (trace only) | Settings.svelte:221-227 (HEAD), lib/profile.ts:122-123 | latitude 91 and "34oops" |
| 7 | MEDIUM | broken | Failed (trace only) | Settings.svelte:104-124, 695-721, 768-770 (HEAD) | failed reads look like unchecked disabled switches |
| 8 | MEDIUM | untested | Not tested | crates/session/src/guest.rs:514-521 | the 2.0 guest's refusal of a minor 2 host has no test |
| 9 | LOW | missing | Partially supported | apps/desktop/src/screens/Settings.svelte:672-682 (HEAD), src-tauri/src/lib.rs:279-282 | Clear matches in a live Pod is refused, but the button is live |
| 10 | LOW | missing | Failed against directive 10.4 | apps/desktop/src/main.ts:31, pod/Queue.svelte:700-745 | no row context menu |
| 11 | LOW | broken | Failed | README.md:6-8, 18 | README still describes a two-person app |
| 12 | LOW | untested | Not tested | services/reports/src/friends.js:331-334 | reopening a full Pod after a departure was not run live |
| 13 | LOW | untested | Not tested | webcontrol.rs, webcontrol.html | Web Control with eight seats |
| 14 | LOW | untested | Not tested | crates/session/src/host.rs:432 (a11b1b0~1) | 1.9 host with a 2.0 guest, no VM run |

Classes: "broken" is built and wrong. "missing" is required and not built. "deferred" would be a gap
that a decision parks; none of the gaps here is parked by a decision (searched docs/decisions,
PROJECT_STATE.md, CHANGELOG.md, docs/design and docs/prompts/owner-messages.md for context menu and
graphs, no hit). "untested" is built and not measured.

---

## 1. HIGH: "In sync" while guest reports are missing (Failed)

Source
- `heldTogether` at apps/desktop/src/lib/standing.ts:71-83. Line 77 reads each other person's report
  with `reportOf(...)?.lock ?? null`. Line 78 then says `theirs.every((lock) => lock === null || HELD.has(lock))`.
  A missing report is `null`, and `null` passes. With this side locked, zero reports gives "held".
- `reportOf` at apps/desktop/src/lib/pod.ts:565-572 returns null when no report exists.
- The engine only lists guests that have sent a report: crates/engine/src/host.rs:390-397
  (`filter_map` over `status_of`). Zero reports gives `others: []`.
- A report never expires: crates/session/src/host.rs:594 stores it, :396-398 returns the last one
  with no age test. A guest that stopped reporting but is still "here" keeps counting as locked.
- On a guest's side only the host's report exists (`reportOf`, pod.ts:570), so a guest's "In sync"
  says nothing about the other guests. The sentence on screen reads as the whole Pod.
- The wording is used at standing.ts:106 (strip) and :191 (compact line).

Reproduction (ran): apps/desktop/src/lib/audit-2.0.test.ts, `finding 1` block, via
`pnpm exec vitest run src/lib/audit-2.0.test.ts`.
- Host view with seven guests all "here", this side locked, six locked reports: `heldTogether` is
  "held". With zero reports it is "held" too. `standing(...)` returns "In sync", and `stripOf(...).lock` too.
  This matches the review (six reports and again zero both read "In sync").
- The `it.fails` test asserting `not.toBe("held")` for both fails today, which is why it is marked.
- With seven locked reports the result is "held", which is correct.
- I did not reproduce the review's transition to "Syncing" when the seventh guest started syncing:
  that follows from line 79 (`some` guest settling) and needs no test.

Expected: "In sync" only when every guest who is here has a current report that is locked. A guest
with no report, or an old one, makes the line "Syncing" or nothing.

Acceptance: remove `.fails` from "does not say In sync while a guest who is here has sent no
report"; it passes. Add: a report older than N seconds counts as missing (needs a report age on
the wire or the engine's receive time in `SeatStatus`). Add a guest-side case that states the
limit: a guest's line says the host and this side are held, not the Pod.

### 1b. Windows tray (Failed, trace only, no test ran)

- apps/desktop/src-tauri/src/tray.rs:104-108: for the host, `friend = state.guests.first()`. Only
  the first guest's presence is read.
- :157-169: when the friend is "Here" the status is made from `facts.lock`, the lock of this side's
  own follower (`Facts::of(state, lock)`, :103). No guest's report is read at all, not even the
  first one's. So the tray says "In sync" when this side is locked, whatever any guest reports,
  and it ignores guests in seats 2 to 7 being reconnecting or gone.
- The header comment at tray.rs:8-10 says "In sync" stands only while the follower of this side
  holds the position, which is accurate to the code, and weaker than the page's own line (standing.ts:71-83), which
  also looks at the other sides.
- The tray module's tests (tray.rs:411 on) are in a product file, so I did not add to them.

Expected: the tray and standing.ts share one rule. Acceptance: a Rust test in tray.rs with a host
view of eight people, guest 3 `Reconnecting`, expects "Reconnecting..." not "In sync"; another
with a locked host and no guest report expects "Connected", not "In sync". Needs `Facts` to carry
the list of presences and reports.

## 2. HIGH: a replacement guest inherits the credit of a track (Failed)

Source
- `QueueItem.added_by` is a seat number: crates/protocol/src/track.rs:111, set at
  crates/queue/src/edit.rs:81, passed on by crates/engine/src/core.rs:352.
- Seats are reused: `free_seat_id` takes the first free one (crates/session/src/host.rs:498-500).
  `free_seat` (host.rs:1267-1279) removes the guest and emits `Left`. It does not touch the queue.
- A guest drops the seat on `Left` (crates/session/src/guest.rs:665-668), so after the departure
  no seat 1 exists on any side. The interface looks the name up by seat at read time:
  apps/desktop/src/lib/pod.ts:453-458 (`seat`), apps/desktop/src/pod/Queue.svelte:353-358 (`person`),
  :630 and :714 (row), :277-286 (the "X added Y" notice).
- Result: while the seat is empty, the credit is not shown. When a new guest takes the seat the
  same id resolves to the new name.

Reproduction (ran):
- Rust: crates/engine/tests/audit_2_0.rs, `a_replacement_guest_does_not_inherit_the_credit_of_a_track`,
  `env -u CC cargo test -p orca-engine --test audit_2_0`. Simulated players and catalog. Kai joins
  (seat 1) and adds "Blue hour" (becomes current) and "Weightless" (upcoming). The view names Kai
  for both. Kai leaves; the host view has no guest 1 and the lookup gives no name. Jules joins, takes
  seat 1, and both item ids are unchanged, and the lookup gives "Jules" for both. The test asserts
  the name is not "Jules"; it is, so the `should_panic(expected = "credited to Jules")` fires.
- TypeScript: apps/desktop/src/lib/audit-2.0.test.ts, `finding 2`, the same three states through
  the page's own `seat()`.

Other cases asked for
- Current and upcoming: reproduced (both asserted in the Rust test).
- History: same lookup (Queue.svelte:630 serves history rows too), so it follows from the source;
  not run separately.
- Reconnect of the same guest: not affected. A returning key keeps its seat (host.rs:432-436 and
  :510-513, `Returned`), so the name stays and the credit stays.
- Restored items: I found no queue persistence across Pods (searched crates/queue, crates/engine
  for restore/persist/saved). The same bug appears for a guest who joins late: its snapshot carries
  items by seats that are empty, so it shows no credit for them until someone takes the seat.

Expected: a track is credited to the person who added it for as long as it is in the queue, and to
nobody else. Fix options, for the owner to pick: (a) carry the adder's display name on the item
(a protocol change, minor 4, or an optional field old sides ignore); (b) do not give a seat out
again while any item (current, upcoming, history) still names it, and say "left the Pod" for an
empty seat; (c) keep `added_by` and add a per-Pod seat generation. (a) also fixes late joiners.

Acceptance: remove `should_panic` from the Rust test and `.fails` where used; the test passes.
Add: a late joiner sees the departed adder's name, or "left the Pod", never a stranger's.

## 3. TEST GAP: lab fixtures carry three seats (Failed, fixed, then Passed simulation)

Source: apps/desktop/fixtures/pod/*.json were written by the engine's `views` example
(`cargo run -p orca-engine --example views -- apps/desktop/fixtures/pod`) at three seats.
`playback.readiness` had three entries in all 13 view files, `availability` three entries in the 8
view files that carry queue items, and `protocol_minor` was 2 in the three telemetry files. The page types say eight (apps/desktop/src/lib/pod.ts:105, `PerPeer<T>` of
eight). The lab itself already makes new items with eight entries
(apps/desktop/src/lab/pod.svelte.ts:111), so only fixture items were short. Queue.svelte:409 and
:419 read `item.availability[person.id].state`, which throws for a seat past 2.
Per-seat data under apps/desktop/src/lab and fixtures.ts: only pod.svelte.ts:111 (already eight);
apps/desktop/src/lab/fixtures.ts has none.

Reproduction (ran): apps/desktop/src/lab/roster.test.ts before regenerating:
`pnpm exec vitest run src/lab/roster.test.ts` gave 12 failed, 3 passed. Sizes 4, 5, 6, 7 and 8
threw `Cannot read properties of undefined (reading 'state')`; sizes 2 and 3 passed.

Change made (lab-only): the example was run into a scratch folder and its output copied over
apps/desktop/fixtures/pod/ (16 files changed). Differences from the old files: eight entries per
seat list, `protocol_minor` 3 in the three telemetry files, a `player.muted` field that the old
files lacked (the local mute landed after they were written), and different random item ids.
presets.json came out identical. After the change `pnpm exec vitest run` passes.

Result: roster.test.ts has 15 tests (the new file) and all pass: eight-seat shape of seven view
files, and the queue row reads (the logic of Queue.svelte `second()` and `troubled()`, copied
into the test because they are inside the component) for 2, 3, 4, 5, 6, 7 and 8 people.
The test does not mount Queue.svelte.

Remaining: the lab's Friends fixture says `seats: 3` (apps/desktop/src/lab/Lab.svelte:162), which
is not wrong but shows no eight-seat listing.

## 4. MEDIUM: the chosen host is lost after naming (Not tested, trace only)

Trace at HEAD, apps/desktop/src/App.svelte:
1. Friends.svelte:289 calls `onjoinhost(friend.id)`; App.svelte:618-621 maps it to `askHost(host)`.
2. `askHost` (314-324): with no usable saved name, `nameFits(name)` is false, so it sets
   `after = "join"` and `screen = "name"` and returns at once (:316-320). The `host` argument is
   dropped; nothing stores it.
3. The Name screen (App.svelte:605) calls `named(value)` (347-358). With `after === "join"` it sets
   `screen = "join"` and stops. Nothing calls `askHost` again.
4. Result: the Join screen shows, no invitation was requested. A second press on the host (now
   `nameFits(name)` is true) goes through at :321-324 and works. That matches the review.
- `wantJoin` (303-311) is the same pattern but needs no argument, so only the Friends path loses data.
- Listed Pods on Join.svelte (`onaskhost`, App.svelte:613 area) cannot reach this: Join is only
  shown after `wantJoin` has a name. Friends is reachable without one.

I did not write a test: App.svelte is a whole-window component with no mounting harness in the
repo, and App.svelte is under edit by the other session.

Fix (not made, product change): keep `pendingHost: string | null`. In `askHost`, set
`pendingHost = host` before showing the Name screen. In `named`, when `after === "join"` and
`pendingHost !== null`, take it, clear it, and call `void askHost(taken)` instead of going to
Join. Clear it on the Name screen's Back (`onback`).

Acceptance (two layers): a pure function in lib, for example `afterName(after, pendingHost)`
returning `{ screen: "join" } | { ask: host }`, with a vitest for both branches; and an e2e step in
scripts/e2e with a profile with no saved name: open Friends, press Join on a listed friend, enter
a name, expect the invitation request (the lab's Friends desk counts calls) and the connecting
button, with no second press.

## 5. MEDIUM: Sync inspector without graphs (Failed against directive 12.2)

- Directive 12.2 (docs/prompts/orca-directive.md:939-945): "Provide small live time-series graphs
  for: playback error, network latency, clock offset. Keep graphs bounded in memory."
- No later decision supersedes it: nothing in docs/decisions, PROJECT_STATE.md, CHANGELOG.md,
  docs/design or owner-messages.md mentions graphs for the inspector.
- apps/desktop/src/pod/SyncPanel.svelte has no svg, canvas or series: it is a list (:140-205)
  plus presets and sliders (:207 on). The three quantities show as single numbers.
- Also in 12.2 and not in the panel (no use of `telemetry.pings` beyond jitter, none of
  `telemetry.history`): latency distribution (pings.rtt_min/median/max exist in the telemetry type,
  pod.ts:325-336), packet loss (`pings.lost`), connection recovery history (`history`), session
  uptime, protocol version (telemetry.protocol_minor), local and expected position.
- The other items named in 12.2 are shown: role via the screen, transport, latency, jitter, offset
  with uncertainty, drift, play latency, corrections, last correction, tuning.

Acceptance: a vitest of a bounded series (a ring of N samples, N named, memory test), a component
test that three graphs render from fixture telemetry, and a lab capture. Each graph needs the
instrumentation as its source (CLAUDE.md: no invented numbers).

## 6. MEDIUM: Sky coordinates (Failed, trace only)

At HEAD, apps/desktop/src/screens/Settings.svelte:215-227 (`savePlace`):
`Number.parseFloat(latField)` accepts "34oops" as 34, and the code only checks `isFinite`.
`storeSkyPlace(lat, lon)` (lib/profile.ts:127-130) stores any finite pair, 91 included.
`skyPlace()` (lib/profile.ts:119-124) then returns null for lat past 90 or lon past 180, so the
live sky falls back to Sunrise (the evenly spread day) with the switch on, and the field still
shows 91. Nothing tells the listener. This matches both reported symptoms.
Expected: the field says what is wrong ("Latitude is between -90 and 90") and nothing is stored
for text that is not a whole number. Acceptance: a vitest on one parse function with "91", "-91",
"34oops", "34.5", "", " 12 ", "1e2", with "34oops" and "91" rejected. The other session's new
apps/desktop/src/lib/settings.ts looks like that function; verify it against these inputs after
it lands.

## 7. MEDIUM: failed Privacy reads look like off switches (Failed, trace only)

At HEAD, Settings.svelte: `usage` is set to null when its read fails (:111-112) and `friendsNow`
likewise (:123-124). The switches render `checked={usage?.enabled ?? false}` with
`disabled={usage === null}` (:768-770), and the three Friends switches the same way (:695-721).
A failed read is therefore an unchecked, disabled switch with no words. CLAUDE.md: "A control that
cannot work is disabled and says why." For privacy switches this also lies: the setting may be on.
Expected: unreadable state shows a line ("Could not read this setting") and no checked state.
Acceptance: a component test with a desk whose read rejects expects the line and `indeterminate`
or an absent switch.

## 8. MEDIUM, untested: compatibility of 1.9 and 2.0

Code paths (protocol MINOR is 3, crates/protocol/src/lib.rs:41):
- 2.0 host, 1.9 guest (minor 2 or lower): crates/session/src/host.rs:430-434 refuses with
  `RefuseReason::Version` before any seat is given. Test: crates/session/tests/pod.rs:160-175
  (minor 1, existing) and crates/session/tests/audit_2_0.rs `a_guest_of_minor_two_is_refused_by_a_host_of_minor_three`
  (minor 2, new; `env -u CC cargo test -p orca-session --test audit_2_0`). Passed simulation.
  A 1.9 guest's own words for the refusal are the old `version` string
  (apps/desktop/src/strings/pod.ts:36), which a 1.9 build has; I did not run a 1.9 build.
- 1.9 host, 2.0 guest: from `git show a11b1b0~1:crates/session/src/host.rs`, the 1.9 host refuses
  only when `hello.minor < MINOR` (line 432 there), so a minor 3 hello passes. It admits and seats
  the guest and answers `welcome` with `agreed_minor` (the lower of the two, line 1346 there), minor
  2. The 2.0 guest then refuses at crates/session/src/guest.rs:514-521 (`welcome.minor < MINOR`,
  `Finish::Refused(Version)`). So the visible result is the right one, but the 1.9 host has seated
  and then lost a guest, and its row of people may flash a guest and its grace period for a
  dropped link may show "reconnecting". This is from reading 1.9 source, not from a run.
- The guest-side refusal at guest.rs:514-521 has no test that I could find (searched
  crates/session/tests and crates/engine/tests for `Version` and `welcome.minor`). TEST GAP.
- Nothing in this audit ran 1.9 or 2.0 builds against each other: Not tested (the VM run belongs
  to the owner's session).

Acceptance: a session test that feeds a `Welcome` of minor 2 to a 2.0 guest and expects
`Finish::Refused(Version)` and a `Leave` frame; plus the VM run (1.9 host with 2.0 guest, 1.9 guest
with 2.0 host) recording what each side shows.

## 9. LOW: Clear matches during a live Pod (Partially supported)

- The shell refuses: apps/desktop/src-tauri/src/lib.rs:279-282 returns `in_pod` while `pods.live()`.
- The page says so after the press: Settings.svelte:395-399 (HEAD) maps `in_pod` to `matchesInPod`
  (apps/desktop/src/strings/settings.ts:128): "Matches can't be cleared during a Pod. Leave the
  Pod, then clear them."
- The button (Settings.svelte:679-682) is disabled only while `clearing`, so in a Pod it is live
  and fails on press. The honesty rule asks for a disabled control that says why.
Acceptance: with a view in a Pod the button has `disabled` and the reason is on screen at once.

## 10. LOW: queue row context menu (Failed against directive 10.4)

- Directive 10.4 (docs/prompts/orca-directive.md:752) lists "Context menu" among what every row has.
- apps/desktop/src/main.ts:31 prevents the context menu everywhere. Queue rows
  (pod/Queue.svelte:630-745) offer inline buttons: remove, attach a link, a drag grip, and a
  click-to-play row; the keyboard has Alt+Arrow to move and Delete to remove (:555-580).
- All actions have a route; only the menu is missing. No decision removes it.
Acceptance: either a row menu (Remove, Play now, Move to next, Use another recording) with a
keyboard route, or an owner decision record that replaces the requirement with the inline set.

## 11. LOW: README (Failed)

README.md:6-8 says "for two people" and "the other joins"; README.md:18 says "a Pod of three".
The 2.0 Pod holds eight (docs/decisions/0019-eight-person-pods.md, CHANGELOG.md Unreleased).
Acceptance: a check that README does not name a seat count other than the SEATS constant, or a
review line in the release checklist.

## 12. LOW: Friends capacity (source Passed simulation for the server path; reopening Not tested live)

- Server: services/reports/src/friends.js:23 `MAX_SEATS = 8`; :167-168 clamp `people` and `seats`
  into 1 to 8; :175-178 the listing is overwritten by each post; :331-334 `askToJoin` refuses with
  409 when `row.people >= row.seats`. So 4 of 8 and 7 of 8 accept, 8 of 8 refuses, and a later post
  of 7 of 8 accepts again, by source.
- Test file: services/reports/test/friends.mjs:106-120 checks 3 of 3 refused, 4 of 8 askable, 8 of 8
  refused, 9 of 20 held to 8. The review says the Worker (version 19dfc26f) passed its live run
  with 4 of 8 askable and 8 of 8 refused; I did not run that and cannot confirm the version.
- I added a case after the 8 of 8 check (friends.mjs: 7 of 8 after 8 of 8 can be asked again). It
  was not run: it needs a running Worker (`wrangler dev` or the live one) and I started nothing.
  `node --check` passes.
- Client: apps/desktop/src-tauri/src/friends.rs:513-526 counts people as the host plus guests that
  are not gone, and lists only while the invitation link exists. The engine closes the link at
  eight (crates/engine/tests/pod.rs `eight_people_hold_one_queue...`, "no invitation while full").
  So at 8 of 8 the app stops listing: the Pod vanishes for friends (a 404 for a stale ask) instead
  of showing "full". The 409 is only reached by a stale client. After a departure the link opens,
  `told != shape` makes the next tick (15 s, friends.rs:23) post 7 of 8 at once (:441).
  Reopening by this path is Not tested.
Acceptance: run friends.mjs against a local `wrangler dev`; and an engine to Worker check that a Pod
of eight leaves the list and returns after one leaves, within one tick.

## 13. LOW: Web Control at eight seats (Not tested)

apps/desktop/src-tauri/src/webcontrol.rs sends the phone a trimmed state (tests at :893-928 assert
that history, pictures, availability, refs and role are cut) and has no seat-indexed list in
source I read (searched for availability, added_by, guests, SEATS, PerPeer). Those tests ran green
in the workspace run. No test or run uses more than two people: Not tested. Decision 0019 already
says "Not tested: eight real players, eight computers, a real network between them".

## Test runs

All at HEAD with the new files in the tree.

| Run | Result | Produced by |
|-----|--------|-------------|
| `env -u CC cargo test --workspace --no-fail-fast` | 512 passed, 0 failed, 10 ignored, over 26 test binaries (sum of the `test result` lines) | cargo log, counted by a script |
| in apps/desktop `pnpm exec vitest run` | 33 files, 311 passed, 1 expected fail (the `it.fails` of finding 1) | vitest |
| `pnpm exec svelte-check --tsconfig ./tsconfig.json --fail-on-warnings` | 258 files, 0 errors, 0 warnings | svelte-check |

The cargo total includes the new engine test (1, a `should_panic` that passes) and session test
(1). The vitest total may include tests of the other session that were in the tree (for example
apps/desktop/src/lib/settings.test.ts); I did not separate them.

## Files changed by this audit

- New: docs/design/audit-2.0.md, apps/desktop/src/lib/audit-2.0.test.ts,
  apps/desktop/src/lab/roster.test.ts, crates/engine/tests/audit_2_0.rs,
  crates/session/tests/audit_2_0.rs.
- Regenerated (lab fixtures): apps/desktop/fixtures/pod/ (16 files, see finding 3).
- Edited: services/reports/test/friends.mjs (one added check, not run).
- No product code was touched, nothing committed, pushed, deployed or started.

## Not checked

- No Windows VM, no real Spotify or TIDAL, no 1.9 program, no live Worker call, no screen capture.
- The tray (1b) and the Name flow (4) are traces. Settings findings 6, 7, 9 are traces of HEAD.
- Web Control at eight people (13), and 1.9 and 2.0 against each other (8) are untested.
