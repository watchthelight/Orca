<!-- <wtl> project: orca | file: docs/decisions/0028-queue-balance.md | author: watchthelight </wtl> -->
# 0028: a Balance button that gives everybody equal turns

- Status: accepted
- Date: 2026-12-17

## Context

The owner's words for 3.0.0: "a balance button that balances everybody's songs so it gives
everybody equal turns when pressed". A Pod's queue is a line in the order tracks were added, so
whoever adds the most tracks takes the most turns. Pressing the button reorders the upcoming
part of the queue so that each person who added something plays in turn. The playing track stays
where it is.

## Decision

**One action, like Shuffle, worked out by the host.** Protocol minor 9 adds the action `balance`
with no fields. The host computes the order from its own authoritative queue
(`Queue::balance`, `crates/queue`) and answers with the `reordered` event that Shuffle already
uses, carrying the whole new order of `upcoming`. The guest applies it with the same code as
any `reordered` event and checks the queue hash, so every side ends identical and nobody has to
trust that two computers work out the same order. The action is under the same queue lock as
Shuffle: a guest whose host has locked the queue is refused with `not_allowed`, and the screen
says "The host has locked the queue." as it does for every queue control. The host's own balance
is `Command::Balance` on the host's side, with no lock.

**The rule.** The function is `orca_balance::order`, pure and in its own crate so the host,
the interface and the phone page's state all use the same code:

1. Each person's upcoming tracks keep their own relative order.
2. People take turns in rounds: round one holds the first track of each person who has any,
   round two the second track of each person who has two, and so on, until every track is
   placed. A person with fewer tracks drops out of later rounds.
3. Inside a round the people stand in the order of their first upcoming track. So the person
   who added the next track goes first, then the person whose first track comes next after it,
   and so on.

"Who added" is the seat in `QueueItem::added_by`, which the host already holds for every track.
A track whose adder a caller cannot tell is given the key `None` by a caller that has such a
case, and those tracks take turns as one more person. The queue itself always has an adder.

Why the rotation starts with the adder of the first upcoming track: the track that is next is
the one the players may already be loading, and it is the one the listeners expect. Rule 3 never
changes which track is first, so a balance never throws away a track that is being prepared.
The current track is not part of `upcoming` and never moves; history never moves.

The function is idempotent: applying it to its own result gives the same list, so pressing the
button twice does nothing the second time. The rounds start from the same person after the
first press as before it, since the first round already stands in the order of first tracks.

An example: upcoming, with the adder after each, is a1 a2 a3 a4 b1 b2. Balanced it is a1 b1 a2
b2 a3 a4. With b1 first (b1 a1 a2 a3 a4 b2) it is b1 a1 b2 a2 a3 a4.

**Nothing to do is not an error.** If the order is already balanced, or fewer than two people
added upcoming tracks, the host's action is a no-op: the revision does not change and no event
is sent. The interface works out the same thing from the list it shows (`balance_off`) and turns
the button off with the reason as its tooltip, so no request is sent: "Nothing to balance yet.",
"Only one person has added tracks." and "Everyone already has equal turns." A host that does
receive a balance for an already balanced queue (the lists differed for a moment) answers with
the no-op outcome, which is not a refusal and shows nothing.

**An older host.** Minor 9 is new, and a host before it reads `{"do":"balance"}` as the action
it does not know and answers `invalid`. So:

- A guest sends `balance` only to a host that agreed on minor 9 or later
  (`orca_protocol::knows_balance`). Against an older host the guest's Orca refuses the command
  itself, with `Refusal::Invalid`, and the button is off with "The host's Orca is too old to
  balance the queue." (`PodView::can_balance`, which the engine sets from the agreed minor).
- The new side does not send an equivalent run of `move` actions. They would not be atomic:
  each move is its own intent, so another person's add, remove or move can come between them
  and the result is not the order that was worked out; the host's queue lock can stop the run
  half way and leave a queue that is neither the old order nor the balanced one; every move
  announces itself as one more change on every side, so the other listeners see the list jump
  a dozen times; and a long queue would need a move for nearly every track. A balance that can
  end half done is worse than a button that says it cannot work with this host.
- A host of minor 9 with guests of minor 8 or less has no trouble: it answers with the
  `reordered` event every minor reads, so the older guests simply see the new order. They have
  no button, and hear it as "The queue order changed", the words they have for an order that
  no single move explains.
- The lowest minor a Pod admits (`MIN_MINOR`) stays 3. Nobody is turned away for not knowing
  the action.

**What every side shows and says.** The reorder is a change of the host's list like a shuffle's,
so the queue's reflow carries each row to its new place on the same move curve and time as any
reorder, and a viewer who asks for reduced motion sees the rows in their new places with no
travel (the global switch of the tweens, `Tweens::reduced`). There is no new motion. Said to a
screen reader through the queue's polite live region: "Queue balanced" to the side that asked,
"<name> balanced the queue" to the others, and the rows that changed places light up for the
others for the same 1.4 seconds as rows somebody else moved. Who pressed it is not a new field:
every event the host sends already carries `by`, the seat that caused it (`EventEnvelope::by`),
and `reordered` is no exception. Minor 9 changes nothing on the wire for this, so every older
minor already receives it and ignores it. What is new is that the sessions keep it (the guest's
replica and the host's own, `reordered()`), and the view says it as `queue.reordered_by` for the
revision that the reorder made. A list that is exactly the balanced order of the list before is
read as a balance, and the seat names the person; when the seat is not known (a copy fetched
whole since, or a name that is empty) the words are "The queue was balanced". When the seat is
this side's own, the words are "Queue balanced", even if the mark of the press has run out.
Anything else that arrives in the same step is told as the swap, the move or the reorder it is.

**Where the button is.** In the queue's footer next to Shuffle and Repeat, in the same size
(32 by 18 pixel icon) and ink. A new icon, `balance`, is drawn in the icon set's own line
style: one 20 pixel grid, a 1.5 pixel round stroke, no fill: a post on a foot, a beam, and a
pan hung from each end. It is in the Svelte table too, since a test holds the two tables to the
same outlines. The control is a button in the tab order like its neighbours. When the queue is
locked the whole row of tools is replaced by the lock's reason, as it was for Shuffle. The phone
page has a Balance button, because it has a Shuffle button, with the same reasons and the lock.

**Not decided here.** Balancing by something other than who added the track (artist, length)
and repeating the balance as tracks are added.

## Consequences

- The wire format has a new action and `MINOR` is 9. A Pod with a 3.0 host and older guests
  works; a 3.0 guest with an older host works without the button.
- Orca 3.0 on both sides, in a real Pod, has not been tried yet: what is tested is in
  `crates/balance`, `crates/queue/tests/queue.rs`, `crates/session/tests/pod.rs`,
  `crates/engine/tests/pod.rs`, the interface and shell tests, and the phone page's tests. A run
  of two computers, one of them on 2.5.6, is what is left (PROJECT_STATE.md).

## Status

Done: the pure rule and its tests (`crates/balance`); `Queue::balance`; protocol minor 9 and the
action `balance` with its fixture; the host's action, its lock and its no-op; the guest's
refusal against a host before minor 9; the footer button with its reasons, the new icon, the
screen reader lines, and the lab states `queue-balance`, `queue-balanced` and
`queue-balance-old-host`; the phone page button; the changelog and PROJECT_STATE.

Passed live (2026-12-17, two copies of the native program on one computer, simulated players,
own data folders, driven through UI Automation by control names; screenshots kept outside the
repository): the host made a Pod, the guest joined by its code over the real transport, the host
added four tracks and the guest two, so the upcoming queue was A A A B B behind a playing track.
Balance pressed on the guest gave, on both sides, the identical order playing, A, B, A, B, A
(round-robin per this record, the playing track unmoved). The host's side read "Bob balanced the
queue" and the guest's "Queue balanced" in the queue's live region. Pressed again, the order did
not change. With "Guests can change the queue" turned off on the host, the guest's tool row was
replaced by "The host has locked the queue." Found and fixed: an off icon button (Balance,
Shuffle, the lyrics button) was dim with a tooltip but still enabled and undescribed for UI
Automation; it now announces the off state and the reason while keeping its tab stop (`orca-interface`
`tests/names.rs`, Passed simulation; not seen again live, to avoid restarting the copies).
Not tested live: the host pressing Balance, an older host, and a Pod of three or more.

Next: a run of two computers, one of them on 2.5.6, to see the older host's answer to the
button and an older guest's view of a balance. The first number of this record was 0026 and
was moved to 0028 on the coordinator's word.

Open: whether the Svelte interface, which keeps shipping until the native one
replaces it, should get the button (only its icon table has it, to hold the two tables equal).
