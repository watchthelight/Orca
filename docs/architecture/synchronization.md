<!-- <wtl> project: orca | file: docs/architecture/synchronization.md | author: watchthelight </wtl> -->
# Synchronization

How two players that Orca cannot hear are kept on one timeline. The wire format is in
[protocol.md](protocol.md) and the interfaces between the crates are in [engine.md](engine.md).
The code is `crates/sync` (clock estimate, drift controller, tuning) and `crates/session`
(`host.rs` decides the timeline, `follow.rs` keeps one player on it).

## Status

| Part | Status |
| --- | --- |
| Clock estimate, drift controller, follower, host and guest sessions | Passed simulation |
| The same against the real Spotify and TIDAL players | Not tested |
| Alignment of what two people hear | Not tested |

The simulation is the real session code on both sides, a link that passes every message through
the real framing and validation, and two stand-in players that take the times measured on the
real ones in G0 ([provider-capabilities.md](../research/provider-capabilities.md)). The results
are under [What the simulation showed](#what-the-simulation-showed). Apart from the command times
quoted from G0, no number on this page was measured on a real player. The live tests of G4
replace the starting values and this page will say which ones held.

## What Orca can know

Orca never touches the audio. All it has is what a player publishes through the Windows media
controls: a state, a track, and a position with the time it was published. Four things follow.

**A position is not a sound.** Between the position a player reports and the sound that leaves
the speakers lie the player's buffer, the audio device and, with wireless speakers, a good deal
more. G0 saw a trace of it: Spotify reported Playing 38 ms after the command and published the
same position again 230 ms later, which suggests the sound began about then (inferred, not
measured). Every error on this page, and the drift value in the interface, compares a reported
position with the timeline. It says nothing certain about what is heard. The hand-set shift in
the tuning (up to one second either way) exists for the part that cannot be measured.

**Positions are sparse.** In five seconds of steady playback Spotify published its position four
times, with gaps between 8 ms and 3.3 s. TIDAL published once per state change. In between, a
position is carried forward from the last publication by the clock. A player that falls behind
is seen at its next publication and not before. A TIDAL player that stalls without changing
state is not seen at all.

**The only correction is a seek.** The media controls have a call for the playback rate. Orca
does not use it (nor the players' own pages, which seek since decision 0011), whether the players accept it was not tested, and nothing here depends on it. A
seek can be heard, so most of the design is about making few of them.

**Nothing can be scheduled.** The media controls take no start time and the players' link
schemes take none. The Spotify web API's start call takes a position and no time (Not tested: it
needs a developer app, issue #2). TIDAL's web API has no public call that controls the desktop
app. None of these interfaces loads a track ahead while another plays. So a start is coordinated
as well as the measured command times allow, and corrected afterwards.

## The timeline

```
Timeline { generation, item, state, position_ms, at }
```

- `at` is host time: microseconds on the host's monotonic clock, zero when the Pod was created.
- `state` is idle (no item), preparing (the sides are loading the item), paused or playing.
- While playing, the expected position at host time `t` is `position_ms + (t - at)`. `at` may
  lie ahead of now: that is a start that has been announced and has not happened yet.
- A new item always begins a new `generation`. Play, pause and seek change the timeline inside
  one generation.
- Only the host's session changes the timeline, for the host's own actions and for the guest's
  intents alike.

The reference is a clock and not a player. The host's player follows the timeline exactly as the
guest's does: both sides run the same follower, the host with a clock offset of zero. If the
host's player were the reference, each of its hiccups would be handed on to the guest.

What the directive asks the session to keep, and where it is:

| Asked for | Where |
| --- | --- |
| Current track | `Timeline.item`, an item of the queue with its `Track` |
| Playback state, reference position, host timestamp | `Timeline.state`, `position_ms`, `at` |
| Playback generation | `Timeline.generation` |
| Playback sequence | `EventEnvelope.seq`, one counter for every event of the Pod |
| Queue revision | `EventEnvelope.rev` and `check` |
| Participant readiness | `Event::Readiness`, `Snapshot.readiness` |
| Per-peer connection status | `Participant.presence`: here, reconnecting, gone |
| Clock offset, its uncertainty, round trip, clock drift | `ClockEstimate` on the guest, sent in `PeerStatus` once a second |

## The guest's clock

The guest sends a ping with its own time `t0`. The host stamps when it arrived (`t1`) and when
the answer left (`t2`). The guest notes when the answer arrived (`t3`).

```
round trip   d = (t3 - t0) - (t2 - t1)
offset       o = ((t1 - t0) + (t2 - t3)) / 2        host time minus guest time
```

The round trip does not say how it divides into the way there and the way back. All that follows
from the four times is that the true offset lies within `o` plus or minus `d / 2`. So every
sample is an interval widened for its age by 100 microseconds for every second.
The estimator starts with the narrowest sample. Sometimes the fastest outbound trip and
the fastest return trip happen in different exchanges. If the common interval cuts the
uncertainty by at least half, use its midpoint and round the half width up.

- Sixteen samples are kept. Six are gathered 120 ms apart after a start or a reset, then one a
  second.
- A sample is dropped when its ping was not asked for, when its four times cannot be true
  together, when it took longer than two seconds, or when its interval does not meet the
  interval of the estimate. Four disagreeing samples in a row mean the path or a clock changed
  for good: the window is thrown away and filled again.
- The rate at which the clocks move apart is the slope of a line through the best sample of
  every eight seconds, reported after 40 seconds and withheld when it is beyond 500 parts per
  million.
- An estimate whose newest sample is older than ten seconds is stale. A stale estimate is still
  used to play on, but nothing is corrected on it: the controller holds.

Pings travel as datagrams beside the message stream, so a large message does not delay them.

Consistently unequal paths bias the midpoint by half the difference in one-way travel times.
A participating Discord Sync guest can also compare an independent [UTC reference](../design/discord-alignment.md#shared-utc-reference)
against this interval. The host still schedules every event on its monotonic clock.

The offset the follower works with is host time minus guest time, two counters that started at
different moments, so its size says only how much later one side was started. What the
inspector shows and `PeerStatus.offset_us` carries is the same estimate said as the host's wall
clock minus the guest's: the host tells when host time was zero (`created_unix_ms`), the guest
knows what its own wall clock read when its time was zero, and the difference of the two is
added. Both readings are whole milliseconds, so that figure is good to about a millisecond on
top of the uncertainty. Nothing is scheduled by it.

## Starting a track together

1. The host moves to the item: a new generation in state preparing.
2. Each side loads the item into its own player and holds it paused at the start. A side reports
   `ready` when its player holds the track, or a failure with a reason.
3. When every side that is present has answered, or after 15 seconds, the host sets the start:
   playing from position 0 at `now + start lead` (600 ms). The lead is the time both sides need
   to hear of the start and to tell their players.
4. Each side presses play ahead of that moment by the time its player takes to start.

The time a player takes from the command until it runs is learned per side: the middle of the
last five starts, each judged 1.5 s after the fact from where the player then was. Before the
first start the side has only a guess. A start that misses by more than a second teaches
nothing, and a start that was pressed late on purpose is judged with the lateness taken out.

A side that is not ready in time is not waited for. The track starts for the side that holds it,
and the other joins as soon as its player holds the track. A side that listens on its own, or
whose player is closed, says so at once and is not waited for at all. A load that begins while
the timeline plays aims at the position the timeline will have reached when the load is done,
going by how long this side's loads have taken.

## Staying together

Each side compares its player with the timeline every 500 ms. The difference, reported position
minus expected position, goes to the drift controller of `crates/sync`:

| Rule | Balanced value | What it is for |
| --- | --- | --- |
| Settling time | 1.5 s after a start, seek or correction | the player's first reports after a command are not used |
| Confirmation | 3 readings, about a second | one odd reading moves nothing. The middle one counts |
| Agreement | readings more than 300 ms apart among themselves are not acted on | outliers |
| Second report | an error up to 300 ms needs two reports of the player that agree, or one that has stood for 5 s. A larger one needs one report | several readings can rest on one report, and one can be wrong by itself: Spotify's was once 125 ms off on 2026-12-25 |
| After a move | a report from before the last command says nothing about it. If none comes for 5 s, the old one is used again | nothing is judged or learned by an old report |
| Threshold | 120 ms | an error above it is corrected with one seek |
| Deadband | 40 ms | once a correction is wanted it stays wanted until the error is under this. An error under the threshold that was never over it is left alone |
| Cooldown | 8 s after a correction, then 16 s and 32 s while corrections keep being needed | no repeated seeking |
| Rate | at most 4 corrections in any minute | the same, as a hard cap |
| Rest | after two corrections in a row that did not halve the error, none for 60 s. An error twice as large, a new start or a seek in the Pod ends it | a seek that does not help is only a jump |
| Lead | the seek is aimed ahead by the time the player takes to act on a seek: 30 ms at first, 180 ms for Spotify | learned from every aimed seek, see below |
| Trust | a reading taken on a stale clock estimate is not acted on | nothing is corrected on a guess |

The states the interface shows are the controller's own: idle, stabilizing, acquiring, locked,
correcting, cooldown, holding.

The two sides do not look at each other. Each holds itself to the timeline, so each may stand
up to the threshold off without correcting, and in the worst case the two stand off in opposite
directions:

| Preset | Threshold per side | Furthest apart without a correction |
| --- | --- | --- |
| Balanced | 120 ms | 240 ms |
| Precision | 70 ms | 140 ms |
| Smooth | 250 ms | 500 ms |

For Balanced that is inside the directive's acceptable 300 ms and outside its preferred 150 ms.
It is the bound, not the usual case: a start that was learned lands far inside it (see the
results). Precision meets 150 ms at the price of more seeks.

## Pause, resume and seek

A pause stops the timeline at the position it had when the host heard of the pause. Each side
pauses its player and then, once the player shows that it stands, moves it silently to that
position if it is more than 50 ms away. A paused player makes no sound, so this costs nothing,
and what is left over is what the side would start off by.

A resume carries no lead: the timeline plays from the paused position as of now. A lead would
put a pause of its own length between pressing play and hearing music. Without one, each side
is late by the time the message took plus the time its player takes to start. A side that would
be less than the deadband late presses play at once. A side that would be later first moves its
paused player ahead to where the timeline will be (expected position, plus the seek's own time,
plus the player's start time, plus 120 ms of room) and presses play when the timeline gets
there.

A seek moves the timeline at once and each side seeks its player if it is more than the
threshold away from the new place.

Every seek of a running player is aimed ahead by the lead, whether it follows a seek in the
Pod or is a correction. The first settled reading afterwards says what the seek missed by, and
the lead less that miss is the time the player took. A miss inside the deadband changes
nothing. Two seeks in a row that took the same time, to within the deadband, are believed
outright. So is the very first seek when it misses by more than the threshold, because then
the starting value does not fit the player at all. A single miss of more than 300 ms teaches
nothing until a second one is like it: the computer was busy. Any other miss moves the lead part of the
way, because one player's seeks differ among themselves: Spotify's by about 60 ms to either
side.

A running player that took a seek is never sent the same place again. If the player does not
show within half a second where it went, the seek counts as made and unconfirmed: it uses up a
correction and teaches nothing. A player that refused is asked again for the place it should
have reached by then. A paused player may be asked again, since nobody hears it.

Going back within three seconds of an item's start returns to the item before it. Later than
that, the item starts again, which is a seek inside the same generation and needs no load.

## The end of a track and the next one

A player that reaches the end of a track by itself goes on to whatever it has next, which is
not the Pod's next track. Two guards prevent that:

- The host ends an item 600 ms before its nominal end and moves to the next.
- A follower pauses its player 450 ms before the player's own end of the track if the Pod has
  not moved on by then.

The price is that the last 0.6 s of an item is not played. There is no gapless playback either.
The next track can only be loaded once the one before has stopped, so between two tracks both
players are silent for the slower side's load plus the start lead.

## What the listener does in the player

A pause pressed in Spotify has to pause the Pod. A pause that Orca sent to Spotify must not be
read as the listener's and sent round again. The follower tells the two apart like this:

| Mechanism | How it works |
| --- | --- |
| One command at a time | a side never has two commands for its player under way, so a change can be matched to the one command that could have caused it |
| Quiet time | for 1.2 s after a command the player's reports are not read as the listener's doing (pause took up to 266 ms to show in G0, play up to 305 ms) |
| Confirmation | a command counts as carried out when the player shows the state it asked for. Until then the follower goes by what it asked for, not by what it sees |
| Intent, not state | what the listener did becomes an intent with an operation id: play, pause, seek, skip. The host decides, and the timeline that comes back is what both followers act on |
| Leaving it be | after passing an intent on, the follower leaves the player as the listener put it for up to 2.5 s while the host answers |
| Generations | play, pause and seek name the generation they were about. If another item is current by the time they reach the host they are rejected as stale |
| Operation memory | the host remembers the last 1024 operation ids. An intent that arrives twice, as it does when the guest sends it again after a reconnect, gets its first answer and changes nothing |
| Sequence numbers | every event has the next number. The guest drops one it has seen, and asks for a snapshot when one is missing or does not fit its copy |
| Acknowledgment | every intent gets an `ack` with its outcome and, when rejected, the reason |
| Attribution | every event names who caused it and the operation id, so a side knows its own action when it comes back |

How a change in the player is read:

| The player shows | Read as |
| --- | --- |
| paused, while the Pod plays | pause |
| playing, while the Pod is paused | play. That player keeps running and the other one catches up |
| a position 1.5 s further on than the clock allows, or 3 s further back | seek. Backward needs more, because a stalling player falls back too and that is for the controller |
| a paused position more than 500 ms from where it was held | seek |
| another track for more than 700 ms | skip. The Pod goes on to its next item, not to what the player picked. The same title and artists with a length within 2 s are the same track |
| a stop or another track within 2.5 s of the track's end | the track ending by itself. No intent |

A side can also stop following. Its player is then left alone entirely and the Pod plays on
without it.

## When something does not work

- **A track one side does not have.** That side reports it and its player is paused. The track
  plays for the other side. A track nobody has is passed over. If nobody holds the item for
  another reason (a closed player, a slow load) the Pod waits paused instead, because passing
  over would only empty the queue.
- **An excerpt.** A player that holds 30 seconds of a longer track plays them and is then paused
  while the Pod plays on. The side shows this as a state of its own.
- **A load that fails** is not tried again by itself. An item is loaded at most three times in
  one generation.
- **A player that does not react.** After three commands in a row without effect the player is
  left alone for five seconds, then ten, up to eighty.
- **A command that never answers** counts as failed after 6 seconds, a load after 30.
- **Resync**, the control in the interface, tries again whatever failed and moves a running
  player to the timeline even when its reports say it is there already. It is what a listener
  presses when what they hear disagrees with what is shown.

The link dropping changes nothing in either player. Each side keeps playing on the timeline it
has. The guest's seat is kept for two minutes. When the guest is back it gets a snapshot, sends
again what was not answered, and its follower compares the player with the timeline as before.
If the Pod ends, both players are left as they are.

## Tuning

Three presets and a custom set. Every value is brought inside a fixed range before use, and the
deadband is kept at or under half the threshold.

| Value | Balanced | Precision | Smooth | Range |
| --- | --- | --- | --- | --- |
| Comparison interval | 500 ms | 250 ms | 1000 ms | 100 to 2000 ms |
| Deadband | 40 ms | 25 ms | 80 ms | 10 to 200 ms |
| Correction threshold | 120 ms | 70 ms | 250 ms | 40 to 1000 ms |
| Correction cooldown | 8 s | 4 s | 15 s | 1 to 60 s |
| Start lead | 600 ms | 800 ms | 600 ms | 200 to 3000 ms |
| Corrections per minute | 4 | 8 | 2 | 1 to 20 |
| Clock interval | 1 s | 1 s | 1 s | 250 ms to 5 s |
| Clock window | 16 | 16 | 16 | 4 to 64 |
| Shift by hand | 0 | 0 | 0 | -1000 to 1000 ms |

The trade is the same in every row: a tighter setting corrects sooner and more often, and each
correction is a short break in the sound. Nobody has to touch any of this. Balanced is the
default and the results below were obtained with it.

Where the starting values come from: the settling time (1.5 s) and the quiet time (1.2 s) cover
the slowest command seen in G0 (305 ms) several times over. The lead of 30 ms is the slower of
the two seeks measured while playing in G0, read from each player's first report. For TIDAL
that holds: 19 to 43 ms over 8 seeks on 2026-12-12. Spotify reports twice after a seek, and by
its second report a seek took 113 to 240 ms over 24 seeks, so a Spotify side starts with
180 ms ([the measurements](../evidence/e2e/README.md#seek-lag)). The start lead has to cover
the way to the guest and the slowest start (305 ms). The threshold and the deadband are
judgments: far enough above the 18 ms by which a reported position missed its target after a
seek in G0 that a correction is not followed by another, and under the 150 ms the directive
prefers. All of them were checked in simulation, and two live Pods on one machine ran with
them (see further down).

## What the simulation showed

Status: **Passed simulation**. Every number in this section was printed by the test `measured`
in `crates/session/tests/together.rs`:

```
cargo test -p orca-session --test together measured -- --nocapture
```

The stand-in players take these times from G0: Spotify-like play 38 ms, pause 266 ms, seek while
paused 129 ms, seek while playing 30 ms, a position published every 3 s. TIDAL-like play 305 ms,
pause 30 ms, seek while paused 33 ms, seek while playing 21 ms, positions on changes only. Their
load times of 1.1 s and 1.6 s lie inside what the real adapters took on 2026-12-11: 0.83 to
1.2 s on Spotify over about 25 loads, 1.46 to 2.13 s on TIDAL over about 20 in preview mode
(the provider table in PROJECT_STATE.md). The link takes 19 ms each way plus up to 4 ms of
jitter. Each case ran once with exact timers and once with timers up to 15 ms late. "Apart" is
the host player's position minus the guest player's at the same instant, which a simulation can
read and a real Pod cannot.

| Case | Result |
| --- | --- |
| First start, start time still a guess of 150 ms | Spotify-like lands 103 to 112 ms ahead of the timeline, TIDAL-like 155 to 167 ms behind |
| First start, the two players of one kind | 0 to 7 ms apart |
| First start, one of each kind | 266 to 274 ms apart until the first correction |
| After the first correction (one seek on the TIDAL-like side, none on the other) | one of each kind: at worst 94 to 103 ms apart for the rest of the track |
| Second start, start time learned | each side within 14 ms of the timeline, pairs at most 13 ms apart, no seek |
| End of a track | the first player stops 480 to 591 ms before the track's end |
| Silence between two tracks, from that stop to the next start | 1742 to 1743 ms with two Spotify-like players, 2199 to 2244 ms with a TIDAL-like one |
| Pause in the guest's player until the host's stands | 286 to 287 ms (Spotify-like host), 51 ms (TIDAL-like host) |
| Play in the guest's player until the host's runs | 61 ms (Spotify-like host), 648 ms (TIDAL-like host, which moves ahead first) |
| Apart after that resume | 10 to 60 ms |
| A player falls 400 ms behind, position published every 250 ms | corrected after 1496 ms |
| The same, position published every 3 s | corrected after 3996 ms |
| Link cut, new connection a second later | guest back in the Pod 1044 ms after the cut, no command to either player |
| Link 60 ms up and 10 ms down | players 25 ms apart, and the guest's reported error does not show it |
| Guest holds a 30 s excerpt | guest's player paused at 29.6 s while the Pod is at 40 s |

Against the directive's targets, in simulation only:

| Target | Result |
| --- | --- |
| Steady alignment preferably under 150 ms, acceptably under 300 ms | once a start has been learned: under 15 ms. On the first track of a mixed pair: up to 274 ms for the first seconds, then about 100 ms |
| A meaningful desynchronization noticed within about two seconds | 1.5 s when the player publishes its position every quarter second. 4 s when it publishes every 3 s, which is near the longest gap G0 saw from Spotify (3.3 s). Not at all for a silent stall in a player that publishes on changes only, as TIDAL does |
| Recovery within about five seconds after the link returns | 44 ms after the new connection, with nothing to correct because neither player was touched |

The first row is why the engine gives each side a starting guess by the kind of player (about
40 ms for Spotify and 300 ms for TIDAL, from G0) and keeps what an installation learns. With
those guesses the stand-ins would start within a few milliseconds of each other, and that would
prove nothing: the stand-ins were built from the same two numbers. Whether the real players
start as G0 measured them is a question for G4.

The Pods between two computers on 2026-12-13 answered it for the page route
(docs/evidence/e2e/two-machines.md). A player has two start delays: one for the first start of
a track it has just loaded, and one for going on after a pause. TIDAL took 310 to 551 ms for
the first and 21 to 46 ms for the second, Spotify 22 to 42 ms and 20 to 35 ms. The follower
learns the two apart, keeps the middle of the last five of each, and starts from 330 ms for
TIDAL's first start and 40 ms for the other three. A player that joins a track that runs is
loaded inside the track and started at once. Spotify took 216 to 225 ms for that, and the
follower does not learn from it. With this in place the only move in a Pod of five starts was
the one after the guest's join.

## What two live Pods showed

Status: **Passed live**, on one machine. Every number in this section is copied from the files
in [docs/evidence/e2e](../evidence/e2e/README.md), which also says what the runs do not show.

On 2026-12-12 `scripts/e2e/two-instances.mjs` took two Orca windows through a whole Pod with
the real players: once with Spotify as the host's player and TIDAL as the guest's, once the
other way round. Balanced tuning. A figure is the player's reported position minus the
timeline's, the median of the samples, and a minus sign means the player was behind.

| Measured | Spotify hosts | TIDAL hosts |
| --- | --- | --- |
| Following for 10 s, host's player | -71 ms | 8 ms |
| Following for 10 s, guest's player | -2 ms | -79 ms |
| After the host's seek, host's and guest's player | 23 ms and -1 ms | -8 ms and -42.5 ms |
| After the guest's seek, host's and guest's player | -49 ms and -4.5 ms | -3.5 ms and 47 ms |
| Both sides locked again after a seek | 3.4 s both times | 3.7 s and 3.9 s |
| Corrections in the whole run | 1, on the TIDAL side | 1, on the TIDAL side |

Against the directive's targets, by reported positions on one machine:

| Target | Result |
| --- | --- |
| Steady alignment preferably under 150 ms, acceptably under 300 ms | the two players' reports were 69 ms and 87 ms apart while following, and at most 51 ms apart after a seek (differences of the rows above) |
| A meaningful desynchronization noticed within about two seconds | Not tested live |
| Recovery within about five seconds after the link returns | Not tested live. The guest left on purpose and was back in the Pod by link in 0.7 to 0.8 s, which is not a dropped link |

What the runs answer and what they leave open:

- The TIDAL side was corrected once on the first track of each Pod and the Spotify side never.
  So TIDAL started more than the threshold from the timeline both times, with the starting
  guess of 300 ms. By how much, and in which direction, was not recorded.
- Spotify stayed 71 and 79 ms behind for the whole listening time. That is under the
  threshold, so nothing moved it. Where it settles differs between Pods: two earlier runs of
  the same day had it 12 ms behind and 19 ms ahead.
- A seek on the Spotify side landed between 49 ms behind and 47 ms ahead, which fits a seek
  time of 113 to 240 ms aimed at with 180.
- Nothing here was measured between two machines, and nothing was measured by ear or by
  microphone.

## Limits

- Reported alignment is not audible alignment. See the top of this page.
- A silent stall in TIDAL cannot be seen, because TIDAL publishes nothing while it plays.
- On the first track of a Pod the start time is a guess, and the two sides may be audibly apart
  until one correction has been made.
- Two sides may stand up to twice the threshold apart without either correcting.
- A player that settles inside the threshold stays there. In the live runs Spotify sat 71 and
  79 ms behind the timeline for as long as it was watched.
- Spotify's seeks take 113 to 240 ms and differ from one to the next, so a seek on that side
  lands up to about 65 ms early or late however well the lead is learned.
- A link that is slower one way shifts the guest by half the difference and nothing shows it.
- Each resume leaves the side that pressed play ahead by about the time its intent took to
  reach the host, within the threshold.
- The last 0.6 s of every track is not played.
- Every track change has a silence of the slower side's load time plus the start lead: 1.7 to
  2.2 s in the simulation.
- A correction is a seek and can be heard.
- TIDAL ignores a seek to exactly 0 ms, so the adapter seeks to 1 ms.

## Considered and not done

- **The guest follows the host's player instead of the timeline.** It would halve the worst
  case, and it would hand every hiccup of the host's player to the guest, on positions that are
  seconds old on Spotify.
- **A trim shortly after every start.** A seek a second and a half into many tracks is worse
  than a first track that is 100 ms off.
- **Dating a guest's play back by half the round trip.** The host cannot check the claim, and
  the gain is under 20 ms on an ordinary link.
- **A start time per kind of player for the silent move before a resume.** The seek's own time
  is already learned per side.
