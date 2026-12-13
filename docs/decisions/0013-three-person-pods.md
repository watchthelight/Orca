<!-- <wtl> project: orca | file: docs/decisions/0013-three-person-pods.md | author: watchthelight </wtl> -->
# 0013: a Pod has three seats

- Status: accepted
- Date: 2026-12-13

## Context

A Pod had two seats, the host and one guest, and that was built into every layer: the
protocol's `ParticipantId` had two values and `PerPeer` two fields, the host's session one guest
seat, the transport one admitted key, and the engine one connection. The owner asked for Pods of
three people in 1.4.0 ("Prioritize three people", 2026-12-13). The third person will use TIDAL;
Spotify's development limit (the owner and one friend) does not change.

## Decision

**Seats.** `ParticipantId` has three values: `Host` (0 on the wire), `Guest` (1) and
`SecondGuest` (2). `PerPeer<T>` holds one value per seat and is sent as an array of three. A
seat nobody holds carries the default value.

**The host stays the hub.** Each guest has one connection, to the host. Guests never connect to
each other. The host's session decides everything for everyone, as before: one queue, one
timeline, one order of events. Three editors need no merging, because every change goes through
the host one at a time and every side applies the events in the host's order.

**The host's session** keeps up to two guest seats. Each seat has its own key, profile, presence,
agreed minor version, memory of intents, rate limit, status report and picture, and its own grace
period after a dropped link. Every output names who it is for: one guest, or every guest who is
here. Events go to every guest.

**Admission.** One join is answered at a time (`busy` otherwise), as before. A Pod with both guest
seats taken refuses with `full`. An invitation lets one person in and is then closed, as before:
the host opens a new link or code for the next seat. The transport keeps the keys of both guests.

**Playback.** The timeline and its starts are the host's. An item starts when every side that is
here holds it, or when the preparation time is over, as with two. Each guest measures its own
clock against the host's and corrects its own drift; Resync from one guest touches only that
guest.

**Versions.** Protocol minor version 2. The handshake (`hello`, `welcome`, `pending`, `refused`)
keeps its shape, so that versions can still tell each other apart: a host of minor 2 refuses a
guest of minor 0 or 1 with `version`, and a guest of minor 2 leaves a host of minor 1 with the same
message. Orca 1.3 and 1.4 therefore do not share Pods; the update is offered in the title bar.

## Consequences

- Every layer changes: protocol, session, queue, engine, transport, shell and interface.
- The interface shows two guests: the people bar, the invitation screen (it stays available
  while a seat is free), who added a track, and availability per person.
- A guest sees both other people, their pictures and presence, through the host.
- Tests for three sides join the session and engine tests; the two-person tests stay.
