<!-- <wtl> project: orca | file: docs/architecture/queue.md | author: watchthelight </wtl> -->
# The Pod queue

What every queue edit means, and why two people editing at once cannot leave the two copies in
different states. The wire format is in [protocol.md](protocol.md). The code is `crates/queue`.

## One line and a mark

```
history            current        upcoming
[ A ] [ B ]        [ C ]          [ D ] [ E ] [ F ]
                     ^ mark
```

The queue is one ordered line of items and a mark. Items before the mark have been played, the
item at the mark is the one both players hold, and the items after it are still to come. Playing
on, going back and repeating the whole queue all move the mark. None of them changes the order of
the line. Edits change `upcoming` and nothing else.

An item is one entry, not one song. The same recording added twice is two items with two ids.
Ids are random and chosen by whoever adds the item, so the sender can show the item at once and
recognize it when the host's event comes back.

## The host decides, in the order it hears

There is exactly one copy that counts: the host's. Each side sends what it wants to do as an
intent. The host takes intents one at a time, its own and the guest's alike, in the order they
reach it, and that order is the order of the queue's history. Two edits made at the same moment
are simply one after the other on the host, and both sides see the result of that one order.

Every change the host makes goes out as events. The guest applies them with the same code the
host used (`Queue::apply`), in the same order, and compares a hash of the result
(`check` in every event) with the host's. If the hashes differ, or an event does not fit, or an
event number is missing, the guest asks for the whole queue again.

The interface may show a change before the host has answered. It keeps the host's copy and its own
unanswered intents apart, and draws the first with the second replayed on top. When the answer
comes the intent is dropped from that list, so a rejected or changed edit falls back to what the
host decided without any special case.

## Places are neighbors, not numbers

An intent never says "position 4". Between the click and the host's decision the other person may
have added or removed something, and position 4 would be a different place. A place names the
item it is next to:

| Place | Lands |
| --- | --- |
| `next` | First of `upcoming` |
| `end` | Last of `upcoming` |
| `after` an item | Directly after that upcoming item. After the current item means first. |
| `before` an item | Directly before that upcoming item |
| `between` two items | After the first if it is still upcoming or current, otherwise before the second |

`between` is what a drag sends: the two rows the item was dropped between. One of them may be
removed while the drag is under way and the drop still lands where the listener put it. If both
are gone the move is rejected as `anchor_gone` and the row goes back to where the host has it.

## What each action does

| Action | Accepted when | Result | Otherwise |
| --- | --- | --- | --- |
| `add` | 1 to 50 new ids, the place can be found, the line has room | `added` | `invalid` for an id that exists or a place that names a new item, `anchor_gone`, `full` |
| `move` | The item is upcoming and the place can be found | `moved` | `gone` when the item is no longer upcoming, `anchor_gone`. No-op when it is already there. |
| `remove` | The item is upcoming | `removed` | No-op when the id is nowhere in the line (it was removed before). `gone` when it has reached the mark or passed it. |
| `clear` | Always | `removed`, naming the upcoming items that existed at the sender's `base_rev` | No-op when there are none |
| `shuffle` | Two or more upcoming items | `reordered`, always another order than before | No-op |
| `balance` | Two or more upcoming items from two or more people, and not in turns already | `reordered`: the rounds of docs/decisions/0026-queue-balance.md, the first upcoming item still first | No-op |
| `repeat` | The mode differs | `repeat` | No-op |
| `jump` | The item is upcoming | `moved` to the front unless it is first, then `transition` | `gone` |
| `availability` | The item is in the line | `availability` | `gone`, `invalid`. No-op when nothing changes. |

`clear` removes what the sender could see. An item the other person added a moment before the
host heard the `clear` was never on the sender's screen, and it stays.

A removed item that is being dragged on the other side: the `move` arrives after the `remove`,
finds the item gone and is rejected as `gone`. The row disappears on both sides.

The same intent delivered twice (after a reconnect) is answered from the host's memory of the
last 1024 operation ids and changes nothing the second time. That memory lives in the session,
not in the queue.

## Capacity

The line holds 500 items. An addition that would pass that first drops the oldest history items,
announced by a `removed` event ahead of the `added` one, so the guest never has to work out by
itself what was dropped. When there is no history left to drop the addition is rejected as `full`.

## Moving the mark

Only the host's session moves the mark, and it says so with a `transition` event that names the
new current item. Both sides then cut the line at that item:

| Cause | The mark goes to |
| --- | --- |
| The track ended, or it was skipped | The first upcoming item. With repeat set to queue and nothing upcoming: the first item of the line. With nothing upcoming and no repeat: past the last item, and playback is idle. |
| The track ended with repeat set to track | The same item again, as a new generation |
| `previous` | The same item again, or the last history item |
| `jump` | The item, which was moved to the front first |
| `play` with nothing loaded | The first upcoming item |
| An item that neither side can play | As if it had ended, with the reason `unplayable` |

`Queue::successor` answers the first row. The rest are decided by the session, which knows the
position and the reason.

## Revisions

`rev` counts edits: it goes up by one for `added`, `moved`, `removed`, `reordered` and `repeat`.
Availability and the mark do not count. The queue also remembers at which revision each item came
in, which is all `clear` needs.

## What is checked

`crates/queue/tests/queue.rs` holds one test per rule above and a property test: random runs of
up to 80 actions from both seats (adds, moves, drags with missing neighbors, removes, clears with
an old revision, shuffles, repeat changes, skips, going back, jumps) on a host queue, with a guest
queue replaying the events. After every event the two must have the same hash, the same revision
and the same snapshot, and the line must hold distinct items within its capacity.
