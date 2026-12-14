<!-- <wtl> project: orca | file: docs/decisions/0019-eight-person-pods.md | author: watchthelight </wtl> -->
# 0019: a Pod has eight seats

- Status: accepted
- Date: 2026-12-14

## Context

A Pod had three seats (docs/decisions/0013-three-person-pods.md). Three was set by Spotify's
development limit on the accounts Orca could sign in. Since 1.8 Orca drives Spotify through
its own app (docs/decisions/0015-spotify-through-its-own-app.md), so that limit no longer
counts. The owner asked for Pods of eight in 2.0 (2026-12-14: "raise the pod cap to 8"), on the
condition that sync holds at eight.

## Decision

**Seats.** `ParticipantId` is a seat number: 0 for the host, 1 to 7 for the guests, given out in
the order people first take a seat. `SEATS` (8) is the one place the number is set, in
`orca_protocol`; the transport, the engine's memory, the friends listing and the interface take
it from there. `PerPeer<T>` is an array of eight on the wire.

**Nothing else changes in shape.** The host stays the hub: each guest has one connection, to the
host, and the host's session orders every change. Each guest measures its own clock against the
host's and corrects its own drift, so a guest more does not change how any other guest keeps
time. A guest keeps every other guest and their pictures, by seat.

**Versions.** Protocol minor version 3. A seat 3 to 7 and an array of eight are not things a
minor 2 side can ignore, so the two refuse each other with `version`, as minor 2 did with minor
1. Orca 1.9 and 2.0 do not share Pods; the update is offered in the title bar.

**The interface.** With four people or more the row of people shows pictures only, with the
name and line kept for a screen reader and shown on pointing. The invitation screen puts more
than three places in rows of four.

## Measured

- `crates/engine/tests/pod.rs`, `eight_people_hold_one_queue_in_time_and_a_free_seat_opens_again`:
  seven guests join one after another on simulated players with start delays of 40 to 340 ms,
  loads of 200 to 920 ms and clocks off by -200 to +200 parts per million. What the last guest
  adds plays on all eight; checked every 5 seconds for a minute, the widest gap to the host was
  11.9 ms (the test fails at 60). Passed simulation.
- `crates/protocol/src/frame.rs`: the largest snapshot with all eight seats taken is 2,519,279
  bytes, against 2,422,349 with three, under 90 percent of the 4 MiB limit.

## Consequences

- The friends service clamps a listed Pod to eight people (`services/reports/src/friends.js`).
  Until that Worker is deployed, a listed Pod of four or more shows as full in the friends list.
- Not tested: eight real players, eight computers, a real network between them.
