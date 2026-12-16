<!-- <wtl> project: orca | file: docs/decisions/0024-handing-the-pod-to-a-guest.md | author: watchthelight </wtl> -->
# 0024: the host can hand the Pod to a guest, who has to say yes

- Status: accepted
- Date: 2026-12-16

## Context

A Pod lives on its host's computer: the host's Orca listens for the guests, and when the host
ends the Pod or closes Orca, the Pod is over for everyone. Lindon's idea, which the owner asked
for on 2026-12-16: "the host can hand hosting to another participant, for example before going
to sleep, so the Pod keeps going. It must never spin up a server on someone's end without their
consent, so it works as an offer". The guest gets a request, "Bash offered to transfer host to
you" with the host's name, with Accept and Decline. "Only on Accept does their side start
hosting and take over the Pod (queue, playback position, seats) without dropping the others.
Decline, or no answer, leaves the current host in place and tells them."

## Decision

**An offer, and nothing before the yes.** Protocol minor 8 adds two actions, one event and two
messages. The host sends `offer { to }` for one guest; everyone hears `offer { to, end }`. That
guest's Orca shows the request. Nothing is bound and nothing listens on the guest's computer
for it: the engine is given a way to make a Pod endpoint (`orca_engine::Maker`), and calls it
when the listener presses Accept and at no other time. A no is `offer_answer { accept: false }`.
With no answer the offer ends after 60 seconds (`orca_session::OFFER_MS`). It also ends when
the host takes it back or the guest leaves or drops. In each of these the host stays the host,
and its screen says which it was.

**On a yes the guest's side becomes the host.** The guest's Orca makes its Pod endpoint, waits
until it can be reached, and answers `offer_answer { accept: true, host }` with the endpoint's
key and relay. The host then makes the endpoint it will dial with, and sends two things: to
that guest `takeover`, with the other guests' seats and the keys they connect with and the key
the old host will connect with; to every other guest `moved`, with where the new host is and
which seat it held. Then it closes its connections and its own endpoint. If the guest could
not start, it answers yes without an address and the offer ends as failed; if the host cannot
make its endpoint, the same.

**What the Pod is goes with it.** The guest already holds a copy of the Pod, kept current from
the host's events: the queue with who added what, who can play it and the reactions, the
timeline, the people, the permissions, the chat. That copy becomes the Pod
(`GuestSide::take_over`). `takeover` adds only what the host alone knew, the keys. The timeline
is put on the new host's own clock at the place the track is at that moment. The old host
turns into a guest with what it knew (`HostSide::hand_over`).

**Seats.** The host is seat 0 in every version of the protocol. So the two swap: the new host
takes seat 0 and the old host sits where the new host sat. Everyone else keeps their seat.
Every side swaps the two seats in what it holds that names a seat, so a track stays its
adder's and a chat line its speaker's.

**The others come back as after a drop.** The new host keeps every other seat for the grace
period, as for a guest whose link dropped, and knows each by its key. A guest that hears
`moved` keeps its seat, forgets what it measured about the old host's clock, and connects to
the new host the way it reconnects after a drop. A new host that does not know the seat yet
says no for a moment; that guest asks again while its seat is kept.

**The players go on.** Each side keeps its engine, its player and the follower that holds the
player to the timeline through the change of role (`orca_engine::pod::life`). The item and its
generation stay the same, so nothing is loaded again. While a side does not know the new
host's clock it leaves its player alone. A controller that was stopped for that moment is
started again when the clock is known (`Follower`, in `crates/session/src/follow.rs`): without
that a guest was not corrected for drift until the next track, which the first runs showed.

**Who can.** Only the host offers. Every seat has to speak minor 8, or somebody would be left
behind: with an older Orca in the Pod the menu item is off and says "Everyone in the Pod needs
Orca 2.5.5 or later." The new host can hand the Pod on or back the same way.

**In the window.** The host finds "Transfer host to <name>" in a guest's menu, next to the
removal. While the offer stands, the end of the row of people says "Asked <name> to host" with
"Take back". The guest reads the request in the same place, with Accept and Decline, and in
the compact player where the question about a join stands. The others read one line. The
outcome is said once: "<name> is the host now.", "<name> declined. You're still the host.",
and so on. The request fades in with the time and curve the row's seats use; nothing moves.

## What does not go with it

- Invitations. The old host's link and code stop working with its endpoint. The new host opens
  a link of its own, as any host does.
- "Ask before letting anyone in" is the host's own setting and starts off at the new host.
- A guest whose link was down at that moment is not told where the Pod went. Its seat is kept
  at the new host for the grace period and it cannot find it.
- What a side asked of the old host and got no answer to. A guest sends its unanswered
  requests again when it is back, as after a drop. The new host's own are answered as
  rejected.
- A question about who has a track that was open. The page asks again.

## What others learn

The guests learn the key and the relay address of the new host's Pod endpoint, as an
invitation would tell them, and connect to it, so the new host sees their addresses the way
the old host did. The new host learns the keys the others connect with, from the old host.
Nothing about an account is in any of it.

## Tested

Simulation: `orca-engine`, `the_host_hands_the_pod_to_a_guest_who_says_yes` (three people, a
no, a yes, and back; no player stops or goes back while the Pod moves, the three are within
60 ms of each other afterwards and locked). Three copies of the real program with simulated
players over the real transport on one computer: docs/evidence/e2e/host-transfer.md. Not
tested: real players, two computers, a Pod of eight, a guest that is away when the Pod moves,
Windows 10.
