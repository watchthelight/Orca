<!-- <wtl> project: orca | file: docs/architecture/protocol.md | author: watchthelight </wtl> -->
# Session protocol, version 1

What host and guest say to each other once a link exists. The typed definitions are in
`crates/protocol`. The files in `crates/protocol/fixtures/v1/` are the reference encoding: a
change that alters a fixture is a protocol change. How the fixtures are made and checked is at
the end of this document.

## Shape

- One QUIC connection, ALPN `orca/pod/1`. The number in the ALPN is the major version. A change
  that an older peer cannot survive gets a new ALPN, and a host may offer several.
- One bidirectional stream opened by the guest, the **control stream**. Everything except timing
  goes over it, in order.
- **Datagrams** for the clock exchange. If the path offers none, a second bidirectional stream
  carries the same packets.

The host is the only writer of session state. The guest sends requests (intents) and reports. The
host answers every intent and announces every change of state as a numbered event.

## Framing

A frame on the control stream is a 4-byte big-endian length followed by that many bytes of UTF-8
JSON holding one object. The payload starts with `{` and ends with `}`.

| Direction | Largest frame | Largest message the rules allow |
| --- | --- | --- |
| Guest to host, before admission | 4 KiB | `hello`, 903 bytes |
| Guest to host, after admission | 256 KiB | `add` with 50 items, 233,622 bytes |
| Either way, after admission | the limit of the direction | `picture` at 32 KiB, 43,729 bytes |
| Host to guest | 4 MiB | `snapshot` with 500 items and all eight seats taken, 2,519,279 bytes |

The sizes in the last column are measured by the test `frame::tests::largest_messages_fit`, which
builds those messages with every text at its limit.

Any of these is a protocol violation, and the receiver closes the connection with code 1:

- a length of zero or over the limit for the direction
- a payload that is not exactly one JSON object
- an object that has the same key twice
- nesting deeper than 127 levels (version 1 messages are at most 7 deep)
- a known message with a missing or mistyped field
- a message that breaks one of the limits in this document

The limits exist so that no peer can make the other allocate without bound or run out of stack.

Numbers:

- Integers are written as integers: no fraction, no exponent, no quotes.
- Every counter and every time is at most 2^53 - 1, so that it stays exact when the interface
  reads it as a JSON number.

A field that may be `null` may also be left out. The reference implementation always writes it.

## Compatibility rules

- Every message is an object with a `t` field naming its type.
- A receiver ignores fields it does not know.
- A receiver ignores a message whose `t` it does not know, and counts it for the inspector.
- `hello.minor` is the highest minor version the guest speaks. `welcome.minor` is the lower of
  the two sides' values. A feature added in a later minor version is used only when the agreed
  minor allows it. Minor version 1 added the `picture` message: a side sends it only to a peer
  whose agreed minor is 1 or more. A minor 0 peer (Orca 1.1) reads it as an unknown type and
  ignores it, and the test `an_unknown_message_type_is_not_an_error` holds that.
- Minor versions 2 and 3 changed the seats, and a seat count is not something a side can
  ignore. Minor 2 (Orca 1.4 to 1.9) has three seats (docs/decisions/0013-three-person-pods.md);
  minor 3 (Orca 2.0) has eight, numbered 0 for the host and 1 to 7 for the guests, and every
  per-seat value (`availability`, `readiness`) is an array of eight
  (docs/decisions/0019-eight-person-pods.md). A host refuses a guest of a lower minor with
  `version`, and a guest leaves a host of a lower minor the same way.
- Minor 9 (Orca 3.0) adds the action `balance`. The answer is the `reordered` event of every
  minor, so a guest of an older minor in a Pod with a minor 9 host just sees the new order. A
  guest sends the action only when the agreed minor is 9 or more; a host before it would call
  it `invalid` (`Action::Unknown`).
- Minor 10 adds Discord Sync. A guest sends the `voice` action only to a compatible
  host. The host assigns the authenticated seat and sends the complete `voices`
  message to compatible guests after a change, on resync and on admission to a
  Pod with choices. It travels outside the queue event sequence. See
  [Discord Sync](../design/discord-sync.md).
- Minor 11 adds an optional `singer_lead_ms` to host status. The host sends
  it only to opted-in listeners that negotiated minor 11 or later. Older
  peers keep their existing status format. The host derives it from ordinary
  player reports and ignores any guest-supplied aggregate.
- Minor 12 adds optional `voice_timing` to status. Only participating
  guests on minor 12 or later exchange it with the host. A guest reports
  its local timing and the host sends the group result. A singer's output
  allowance goes to listeners only. Older peers keep the previous fields.
- Minor 13 adds an optional `utc_anchor` to host status during Discord Sync.
  Only participating guests at minor 13 or later receive it. Guests never
  supply the host with a time reference.
- Field names, type names and enumeration values are lower-case with underscores and never change
  meaning within a major version. The test `tests/names.rs` pins every one of them.

Enumerations come in two kinds:

| Kind | Unknown value | Which |
| --- | --- | --- |
| Labels | Read as "something else" and shown that way | provider, capability, availability state, refusal reason, end reason, transition reason, timeline cause, load failure, rejection reason, participant change, follow mode, player state, lock state |
| State | Protocol violation | play state, repeat mode, presence, readiness, ready outcome, intent outcome, voice mode |

An unknown `do`, `e`, `at` or `via` is not a violation either. The host rejects an intent with an
unknown action or place as `invalid` and refuses an unknown way of asking for admission. A guest
skips an unknown event, and the queue check on the next event tells whether that mattered.

## Identifiers and time

| Name | Encoding | Meaning |
| --- | --- | --- |
| Pod id | UUID string | Random per Pod |
| Participant id | Integer | 0 is the host, 1 is the guest |
| Item id | UUID string | Chosen by whoever adds the item; never reused |
| Operation id | UUID string | Chosen by whoever sends the intent; never reused |
| `seq` | Integer | Event counter, plus one for every event, never repeats in a Pod |
| `rev` | Integer | Queue revision, plus one for every event that adds, moves, removes or reorders items or sets the repeat mode |
| `generation` | Integer | Playback generation, plus one for every `transition` event |
| Host time | Integer microseconds | The host's monotonic clock, zero when the Pod was created |
| Positions and durations | Integer milliseconds | |

UUIDs are written in lower case with hyphens.

## Text from the other side

Every string that arrives from a peer is data. Limits are enforced when a message is decoded, and
a message that breaks one is a protocol violation.

| Field | Limit |
| --- | --- |
| Display name | 1 to 40 characters and at most 120 bytes; no white space at either end; no text direction marks |
| Application version | 1 to 32 bytes |
| Track title, album | 1 to 300 bytes each |
| Artist | 1 to 150 bytes each, 1 to 8 per track |
| Version note ("Live", "2011 Remaster") | 1 to 100 bytes |
| ISRC | 12 characters: two letters, three letters or digits, seven digits, upper case |
| Provider track id | 1 to 64 bytes from `A-Z a-z 0-9 _ - : .` |
| Provider ids per track | 4 at most |
| Cover address (`artwork`, from 1.5.2) | `https://` and at most 256 bytes of printable ASCII without quotes or backslashes |
| Any of the above | No control characters, no line or paragraph separators |

Text direction marks are U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069. They can
make a name read as something else. Track text may contain them, because real titles do, and the
interface isolates every piece of remote text when it draws it.

Other limits: a track lasts 1 ms to 24 hours, a year is 1 to 9999, an avatar hue is 0 to 359, a picture is at most 32 KiB, a
profile names at most 32 capabilities, an `add` carries 1 to 50 items, and a Pod queue holds at
most 500 items counting history, the current item and the upcoming ones.

## Handshake

```
guest                                   host
  |--- hello ----------------------------->|   proof of an invitation, or "my seat"
  |<-- pending ----------------------------|   only when the host must say yes first
  |<-- refused ----------------------------|   or
  |<-- welcome ----------------------------|
  |<-- snapshot ---------------------------|
  |<== events, acks, status ===============|
  |=== intents, ready, status ============>|
```

`hello` must arrive within 5 seconds of the connection. The admission rules are in
[invitations.md](invitations.md).

```json
{"t":"hello","minor":0,"app":"0.1.0",
 "name":"Sam","avatar":{"hue":212},"provider":"tidal",
 "caps":["observe_track","position","play","pause","seek","load_track"],
 "admit":{"via":"invitation","proof":"<64 lower-case hex characters>"}}
```

`admit` is `{"via":"invitation","proof":...}` for a first entry and `{"via":"seat"}` for a guest
that comes back to the seat held for its key.

The four fields `name`, `avatar`, `provider` and `caps` are a **profile**. `provider` is
`spotify`, `tidal`, `simulated` or `none`. `caps` lists what the participant's player can do
through permitted interfaces right now, so that the other side can disable a control instead of
letting it fail: `observe_track`, `artwork`, `position`, `play`, `pause`, `seek`, `next`,
`previous`, `load_track`, `search`, `observe_queue`, `modify_queue`, `events`.

```json
{"t":"pending","wait_ms":60000}
```

`pending` tells the guest that the host is being asked and how long the host has. While it waits,
each side shows the match number it computes from the connection
([invitations.md](invitations.md)). It is not sent over the link.

```json
{"t":"welcome","minor":0,"pod":"<uuid>","you":1,
 "host":{"name":"Bash","avatar":{"hue":28},"provider":"spotify","caps":["play","pause"]},
 "created_unix_ms":1797033600000,"grace_ms":120000,
 "permissions":{"queue":true,"playback":true}}
```

- `created_unix_ms` is the host's wall clock at host time zero. It is used only to show times and
  clock offsets in familiar terms. Nothing is scheduled by it.
- `grace_ms` is how long the host keeps the seat when the link drops.
- `permissions` is what the guest may do. Both are true unless the host changed a setting.

`refused.reason` is one of `full`, `busy`, `invitation`, `declined`, `no_answer`, `expired` (the
seat this guest held was given up), `closed` (the Pod is ending) and `version` (reserved for a
host that cannot serve this guest's version; a 1.0 host never sends it). After `refused` the host
closes the connection with code 2.

## Snapshot

The whole session state at one event number. The guest replaces what it has with it.

| Field | Content |
| --- | --- |
| `seq` | The last event included |
| `participants` | The occupied seats, the host's always among them: `id`, the profile fields, `presence` (`here`, `reconnecting`, `gone`) |
| `queue` | `rev`, `repeat`, `history`, `current`, `upcoming` as full items |
| `timeline` | See below; its `item` is the id of `queue.current` |
| `readiness` | One value per seat, an array of eight in seat order: `waiting`, `ready` or `failed` for the current generation |
| `permissions` | What the guest may do |

A snapshot is sent after `welcome`, after every reconnect, and whenever the guest asks with
`resync`.

## The queue is one line with a mark

The Pod queue is a single ordered line of items and a mark on the current one. Items before the
mark are `history`, items after it are `upcoming`. Playing on moves the mark. It never reorders
anything, so going back and repeating the whole queue need no second list.

```
history            current        upcoming
[ A ] [ B ]        [ C ]          [ D ] [ E ] [ F ]
                     ^ mark
```

The line holds at most 500 items. When an addition would pass that, the oldest history items are
dropped first, and if there is no history left the intent is rejected as `full`. The semantics of
every edit are in [queue.md](queue.md).

## Queue items and tracks

```json
{"id":"<uuid>","added_by":1,"added_unix_ms":1797033784000,
 "track":{"isrc":"TCAAW1157071","title":"Subwoofer Lullaby","artists":["C418"],
          "album":"Minecraft - Volume Alpha","version":null,"duration_ms":208562,
          "explicit":false,"year":2011,
          "refs":[{"provider":"tidal","id":"488529245"},
                  {"provider":"spotify","id":"2hLRXbh7TwezpksciMibG1"}]},
 "availability":[{"state":"matched","confidence":100},
                 {"state":"pending","confidence":null},
                 ...six more, one per seat, in seat order]}
```

The example is a real recording, measured in G0 (the array of eight is shortened here)
([provider-capabilities.md](../research/provider-capabilities.md)).

- `isrc`, `album`, `version`, `explicit` and `year` may be `null`.
- `refs` are the provider ids the adding side knows. The other side finds its own.
- `artwork`, from 1.5.2, is the cover the adding side shows, left out when it has none. The
  other sides show it at once where it is on a host they fetch covers from (Spotify's and
  TIDAL's image hosts), and their own catalog's cover only where none came. Earlier versions
  ignore it.
- `availability.state` is `pending`, `matched` (same recording), `alternative` (a different
  release of the same song, offered, never substituted silently) or `unavailable`. `confidence`
  is 0 to 100 and is required for `matched` and `alternative`.
- `added_unix_ms` is the host's wall clock when it accepted the item, for display.
- No artwork crosses the link. Each side shows the artwork of its own provider
  ([decision 0003](../decisions/0003-each-peer-renders-its-own-provider.md)).

## Timeline

```json
{"generation":7,"item":"<uuid>","state":"playing","position_ms":0,"at":183250000}
```

`state` is `idle` (nothing loaded, and `item` is `null`), `preparing` (both sides are loading the
item and holding it at `position_ms`), `playing` or `paused`. The expected position at host time
`now` is:

```
playing:    position_ms + max(0, now - at) / 1000      capped at the track's duration
otherwise:  position_ms
```

`at` may lie slightly in the future. That is how a start is scheduled: both sides hold the item
ready at `position_ms` and let it run at `at`.

## Intents

```json
{"t":"intent","op":"<uuid>","base_rev":41,"generation":7,
 "action":{"do":"move","item":"<uuid>","place":{"at":"after","item":"<uuid>"}}}
```

| `do` | Fields | Effect when accepted |
| --- | --- | --- |
| `add` | `items` (1 to 50, each with a new `id` and a `track`), `place` | Items enter `upcoming`, together and in order |
| `move` | `item`, `place` | Item moves within `upcoming` |
| `remove` | `item` | Item leaves `upcoming` |
| `clear` | | Removes the upcoming items that existed at `base_rev` |
| `shuffle` | | Reorders `upcoming` once |
| `balance` (minor 9) | | Reorders `upcoming` so that each person who added a track takes turns; answered with `reordered`. A host before minor 9 answers `invalid`, so a guest sends it only to a host of minor 9 or later (docs/decisions/0028-queue-balance.md) |
| `repeat` | `mode`: `off`, `track`, `queue` | Sets the repeat mode |
| `play` | | Resumes, or starts the first upcoming item when nothing is loaded |
| `pause` | | Holds |
| `seek` | `position_ms` | Moves the position within the current item |
| `skip` | `item` | Ends the named item early, if it is still the current one |
| `previous` | `item` | Restarts the named item, or returns to the one before it |
| `jump` | `item` | Makes an upcoming item the current one now |
| `availability` | `item`, `availability` | Records what the sender's provider can play |
| `profile` | `profile` | Changes the sender's own name, avatar, provider or capabilities |

`place` names neighbors by id, never positions by number:

| `place` | Meaning |
| --- | --- |
| `{"at":"next"}` | First of `upcoming` |
| `{"at":"end"}` | Last of `upcoming` |
| `{"at":"after","item":id}` | Directly after an upcoming item, or after the current one |
| `{"at":"before","item":id}` | Directly before an upcoming item |
| `{"at":"between","after":a,"before":b}` | Where a drag ended: after `a` if it is still there, otherwise before `b` |

A place must not name the item that is being moved or added, and the two neighbors of `between`
must differ.

Playback intents carry the `generation` the sender saw. If the current item has changed since,
the intent is about a track that is over, and it is rejected as `stale`. Queue intents carry
`base_rev` for the record and for `clear`. They are not refused for being stale, because they
name items and neighbors by id ([queue.md](queue.md)).

The host answers every intent exactly once:

```json
{"t":"ack","op":"<uuid>","outcome":"applied","reason":null,"seq":412}
```

`outcome` is `applied`, `noop` (nothing to do: already removed, already skipped) or `rejected`
with a `reason`: `not_allowed`, `gone`, `anchor_gone`, `full`, `stale`, `invalid`, `too_fast`.
Only a rejection has a reason. `seq` is the host's event counter at the time of the answer: every
event the intent caused has a number up to it and was sent before the `ack`.

The host remembers the outcome of the last 1024 operation ids, so an intent that is sent again
after a reconnect gets its first answer and changes nothing twice. It accepts 20 intents per
second from the guest, with bursts of 40. Beyond that the answer is `too_fast`.

## Events

```json
{"t":"event","seq":413,"at":185000000,"by":1,"op":"<uuid>","rev":43,"check":"7159c8ae09f1d106",
 "ev":{"e":"moved","item":"<uuid>","after":"<uuid>"}}
```

| `e` | Fields | Meaning | `rev` |
| --- | --- | --- | --- |
| `added` | `items`, `after` | Full items entered `upcoming` after the named upcoming item (`null`: at the front) | +1 |
| `moved` | `item`, `after` | An upcoming item now follows the named upcoming item (`null`: it is first) | +1 |
| `removed` | `items` | Items left the queue | +1 |
| `reordered` | `order` | Every upcoming item, as ids, in the new order | +1 |
| `repeat` | `mode` | New repeat mode | +1 |
| `availability` | `item`, `who`, `availability` | One side's availability for one item | same |
| `transition` | `timeline`, `reason` | The current item changed. The mark moves to `timeline.item`, or past the last item when that is `null` | same |
| `timeline` | `timeline`, `cause` | Same item, new timeline | same |
| `readiness` | `generation`, `who`, `state`, `reason` | One side reported ready, or failed to load, for a generation | same |
| `participant` | `participant`, `change` | A seat as it is now, and what happened: `joined`, `dropped`, `returned`, `left`, `updated` | same |
| `permissions` | `permissions` | The host changed what the guest may do | same |

`transition.reason` is `start`, `ended`, `skip`, `jump`, `previous`, `repeat` or `unplayable`.
`timeline.cause` is `play`, `pause`, `seek`, `start` or `resync`. A `jump` is announced as a
`moved` that puts the item first, followed by a `transition`.

`by` and `op` say who caused the event and with which intent, so the sender can match its own
optimistic change. They are `null` for things the host's engine decided (a track ended).

`check` is a 64-bit FNV-1a hash of the queue as it stands after the event, written as 16
lower-case hex characters. Its input is:

| Bytes | Content |
| --- | --- |
| 4 | Number of history items, big-endian |
| 16 each | The history item ids, oldest first, as the 16 bytes of the UUID |
| 1, or 17 | `0x00` when there is no current item, otherwise `0x01` and the current item id |
| 4 | Number of upcoming items, big-endian |
| 16 each | The upcoming item ids, next first |
| 1 | Repeat mode: 0 off, 1 track, 2 queue |

The guest applies the event to its copy and compares. A mismatch means the two copies have
drifted apart: the guest asks for a snapshot with `resync` and reports the incident to the
inspector. The hash guards against mistakes, not against the host, which is the authority on the
queue anyway.

A guest drops an event whose `seq` it has already seen, and treats a gap as a reason to `resync`.

## Pictures

Since minor version 1 a participant may have a picture, a small WebP image. The profile still
carries only the avatar hue, because `hello` may not be larger than 4 KiB before admission. The
picture follows in its own message, once each way, after the sender is in the Pod.

```json
{"t":"picture","of":1,"image":"UklGRh...base64..."}
{"t":"picture","of":0,"image":null}
```

- `of` is a seat: 0 in the host's own picture, the guest's own seat in a guest's. The host also
  passes each guest's picture on to the other guests, with that guest's seat.
- `image` is the WebP file in standard base64 with padding, or `null` for no picture or a removed
  one. At most 32 KiB (32,768 bytes) before encoding, and the bytes start with a WebP RIFF
  header: `RIFF`, four length bytes, `WEBP`. Anything else is a protocol violation at decode. The
  protocol checks the header and the size. Decoding the image is the interface's business.
- The host sends its picture right after `snapshot`, on every admission and on every return of a
  guest, when it has one. The guest sends its picture when it has joined or returned and has one.
  Either side sends a new `picture` when the person changes it during the Pod.
- A guest whose `of` is not its own seat speaks for somebody else, and a host that sends a
  guest that guest's own seat as `of` does too. Both are protocol violations: the receiver closes
  the connection with code 1, as for any other message that breaks a rule.
- A side that never sent a picture, or sent `null`, has none. The receiver shows the avatar hue.
- A side sends `picture` only when the agreed minor is 1 or more. The host holds a guest's
  picture for the guest's seat only: when a new guest takes the seat, the old picture is gone.

## Reports from each side

`ready` answers a `transition`: the side has the item loaded and held at the start position, or
could not load it.

```json
{"t":"ready","generation":8,"outcome":"ready","reason":null,"load_ms":1251}
```

`outcome` is `ready` or `failed`. A failure has a `reason`: `unavailable` (the service does not
have the recording), `player` (closed or not controllable), `timeout`, `mismatch` (the player
loaded something else) or `independent` (the participant is listening on their own). `load_ms` is
how long loading took.

`status` goes both ways about once a second and on every change. It carries what the inspector on
the other side shows about this side. Every number in it was measured by the sender, and a number
that is not known is `null`. A `status` is a report. It never changes session state.

| Field | Content |
| --- | --- |
| `seq` | The last event the sender has applied |
| `generation` | The generation the playback numbers are about |
| `follow` | `following`, or `independent` when the participant listens on their own |
| `player` | `absent`, `idle`, `loading`, `playing`, `paused`, `error` |
| `position_ms`, `position_at` | The position the player last reported and the host time of that reading |
| `voice_timing` | Optional object with `synced` (boolean) and `output_ms` (0 to 200). Zero means no extra allowance. |
| `singer_lead_ms` | Optional signed lead of the current singer (older hosts may report a pair), from -120 to 120 ms. A positive value reduces listener delay. |
| `error_ms` | Reported position minus expected position. Positive is ahead. |
| `lock` | Drift controller state: `idle`, `acquiring`, `locked`, `correcting`, `cooldown`, `stabilizing`, `holding` |
| `corrections` | Corrections made since the sender joined |
| `offset_us`, `uncertainty_us` | Estimated host wall clock minus the sender's wall clock, and the half-width of the interval the estimate lies in |
| `rtt_us` | Round-trip time of the clock exchange |
| `utc_anchor` | Optional host UTC estimate at monotonic zero (`unix_zero_us`), monotonic reading at measurement (`measured_us`) and estimated `uncertainty_us` from 1 to 300000. All are integer microseconds. |
| `drift_ppb` | Estimated rate at which the two clocks move apart, in parts per billion |

`error_ms` compares positions that the players report. It says nothing certain about what is
heard, and the interface labels it that way. `offset_us` is about clocks, not about playback.

The host is the reference clock. It has no estimate to make and sends `null` for the last four
fields.

## Ending

- `leave` from the guest: the seat is freed at once.
- `ended` from the host, with `reason` `host_ended`, `host_quit` or `removed`, then the
  connection closes with code 3.
- A connection that drops without either is a lost link, handled as described in
  [transport.md](transport.md). A guest whose host does not return within the grace period ends
  the Pod on its own side. No message can tell it so, because the link is gone.

## Clock packets

Binary, big-endian, sent as datagrams.

| Packet | Bytes | Layout |
| --- | --- | --- |
| Ping, guest to host | 13 | `0x01`, sequence (4), guest send time (8) |
| Pong, host to guest | 29 | `0x02`, sequence (4), guest send time (8), host receive time (8), host send time (8) |

Guest times are microseconds on the guest's own monotonic clock and are only echoed back. Host
times are host time. A packet of any other length or kind is dropped and counted. What the guest
does with the four timestamps is in [synchronization.md](synchronization.md).

## Close codes

| Code | Meaning |
| --- | --- |
| 0 | Normal |
| 1 | Protocol violation |
| 2 | Refused |
| 3 | Pod ended |

## Fixtures, vectors and how they are checked

| What | Where | Checked by |
| --- | --- | --- |
| Messages that must round-trip | `fixtures/v1/guest/`, `fixtures/v1/host/` | `tests/fixtures.rs` |
| Messages that must be refused, each with the reason | `fixtures/v1/reject/` | `tests/fixtures.rs` |
| Messages from an imagined newer peer that must still be read | `fixtures/v1/tolerate/` | `tests/fixtures.rs` |
| Wire names of every enumeration value | | `tests/names.rs` |
| Key derivation, proofs, tickets and queue checks | `fixtures/v1/vectors.json` | `tests/vectors.rs` and `scripts/checks/protocol_vectors.py` |

The fixtures are written as plain data by `scripts/checks/protocol_fixtures.py`, which does not
call the Rust code. Run without arguments it reports any fixture file that no longer matches it,
and the pre-commit hook runs it that way. The files in `guest/` and `host/` tell one story: a
snapshot at event 411, then events 412 to 424 with the intents, answers and reports that belong
to them. Comments in the script say which answer belongs to which intent.
The vectors are computed by `scripts/checks/protocol_vectors.py`, a second implementation in
Python with other libraries, and the Rust test has to arrive at the same values.

```
cargo test -p orca-protocol
python scripts/checks/protocol_fixtures.py
python scripts/checks/protocol_vectors.py        (needs argon2-cffi and blake3)
```
