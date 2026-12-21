<!-- <wtl> project: orca | file: docs/decisions/0029-synced-lyrics-from-lrclib.md | author: watchthelight </wtl> -->
# 0029: synced lyrics from lrclib.net

- Status: proposed, for 3.0.0. Built on branch `v3-lyrics`; it asks the owner's word on the
  points under "For the owner".
- Date: 2026-12-17

## Context

The owner asked on 2026-12-16, and again on 2026-12-17: "Synced lyrics like Spotify: optional
toggle, scrolling panel, current line lit, existing motion tokens. LRCLIB (no key), lookup by
title/artist/duration, synced to player position and Pod-wide; none shown when not found."

Orca has not sent the name of a track to anyone but the music services themselves and, for the
queue, to the other people in a Pod. Lyrics come from a fifth party, lrclib.net, a free and open
lyrics database (https://lrclib.net/docs). This is a new outside connection, so the privacy
policy, the threat model and the network records have to say so, and it is off until the
listener turns it on.

## Decision

**What is sent, and to whom.** Only to `lrclib.net`, over https on the default port, no
redirect, no proxy (the client of the report service, the sky maps and Web Control). A request
is one of two:

- `GET /api/get?track_name=&artist_name=&album_name=&duration=`: the track's title, its first
  artist, its album when the track has one, and its length in whole seconds. The service
  answers only when the length is within two seconds of its record's.
- `GET /api/search?track_name=&artist_name=`: the title and the first artist, when `get` found
  no record, or one without synced lyrics. The search is the fallback the service's own
  documentation gives. A record from the list is taken only when its title and artist are the
  track's (marks like "(Remastered)" and a part after " - " set aside) and its length is within
  the same two seconds. Wrong words are worse than none.

The service also sees what any request shows it: the public address of the listener's computer
and the `User-Agent`. The `User-Agent` is the one the service asks for: `Orca/<version>
(https://github.com/watchthelight/Orca)`. It names the program, its version and the project's
page, and nothing of the listener. No cookie, no id, no key, no account, no audio, no name of
the listener or the Pod and no one else's track is sent. At most two requests are made for a
track, one after the other (300 ms between them), and a `Retry-After` of 429 or 503 is waited
out, up to 300 seconds, for every track in between. A track the service cannot be asked about
(no title, no artist, a length outside 1 to 3600 seconds) is not asked about at all.

**When.** Only while the switch is on, and only for the Pod's current track, when it changes.
Off, nothing is asked: the code that looks at the Pod's views returns before it builds a
query (`orca_app::lyrics::Lyrics::on_view`, tested with a counting stand-in service in
`off_sends_nothing_however_many_views_come`). Turning the switch off ends a lookup before its
next request (`turning_off_between_the_requests...`) and drops what was kept. Starting Orca with
the switch on asks nothing until a Pod plays a track. All of it runs on the shell's runtime
(`crates/app`), never on a window's thread.

**Why no key.** The service needs none: "No API key is required, and anonymous API access
remains available". An identified client ("a `User-Agent` naming your application") has about
90 requests a minute per address, which a Pod's one lookup per track does not approach. The
service offers an optional registration of an application for higher limits and a public
application id; Orca does not use it, because it would tie every copy of Orca to one account at
lrclib.net for no need Orca has. If the allowance is ever too small, registering is the way,
and it is the owner's to decide.

**What is cached.** In memory only, for the run: the lines of up to 64 tracks, a track the
service does not have for 10 minutes (it may be added, the service says), a failed lookup for
60 seconds. Switching lyrics off clears it. Nothing of lyrics is written to disk but the switch
itself (`lyrics.json` in Orca's folder, `{"on":true}`). A cache on disk would keep other
people's words after the listener turned the feature off, for the sake of a lookup that takes a
fraction of a second, so it is not made. If one is made later it needs this record changed
first.

**Pod-wide without a protocol.** Every member looks the track up for themselves, from the
track the Pod has in its queue (`PodView.queue.current`: the same title, artists, album and
length for everyone), and follows the Pod's own position (`PodView.position_ms`, carried
forward with `orca_lyrics::carried`: the position the stage and the seek bar show), so every
member who has lyrics on sees the same line, to the accuracy of the Pod's own sync. Nothing
goes over the Pod's connection: no new action, event or message, no protocol minor, and an
older Orca in the same Pod is not affected. A member with lyrics off sees none, and a member
whose lookup finds nothing sees none: the others are not told. The lines are the service's
for a recording of that length; a member's player may play another master a second longer, and
the line then follows the Pod's position and not the sound.

**Reading what comes back.** The text of an answer is read as LRC (`[mm:ss.xx] words`,
several times before one line, `[offset:+500]`, word marks cut out). It is bounded because
whoever published it chose every byte: 256 KB of text, 2000 lines, 300 characters a line, no
control character. Plain lyrics without time, an instrumental, no record and no answer all end
the same way, on the owner's word ("none shown when not found"): no lyrics text is shown. The
panel shuts if it is open, and the lyrics button in the controls is off, with "No synced lyrics
for this track." as its tooltip, so that nothing fails silently (`CLAUDE.md`). The switch stays
reachable in Settings, Privacy.

**The panel.** One of the Pod's panels beside the stage, in the queue's place like the chat,
with the chat's head. Its list scrolls by itself to keep the line being sung in the middle,
and that line is lit. Both use the tokens that exist: the list moves as rows move to new places
(`duration::MOVE`, 240 ms, the standard curve) and a line lights as a control changes state
(`duration::STATE`, 150 ms); with reduced motion both are at their end at once
(`motion_ms(.., true)`). The switch at its foot is the sync panel's switch. The Pod's controls get a button with the
microphone icon (`aria-pressed`, as the chat's, beside it) that opens the panel, and it is
there only where the shell can show lyrics (`Pod.lyrics`), so the Pod screen of every other state
is the one it was. The panel's switch is the toggle, so the words about what is sent stand next
to it. Settings, Privacy has a row with the same switch and words that names what is sent. The list is a scrolling region: the window moves it to the line being sung as the
movement above runs, and a scroll by hand holds until the next line. The line being sung is one
polite live region for a screen reader, so each line is read as it comes and not the whole list.
The switch and the button have tooltips. Escape closes the panel, Enter and Space press the
focused control, Tab visits the way back and the switch.

## What the words say

The panel's first state is the consent, in the place the switch is: "Lyrics are off. When you
turn them on, Orca sends the title, artist, album and length of each track to lrclib.net to
find its lyrics, only while they are on." The switch's tooltip: "Looks up each track's lyrics at
lrclib.net while this is on".

`docs/legal/privacy.md`, which the program shows in Settings and in the intro, changes in five
places (date 17 December 2026):

1. The short version's sentence "Something leaves your computer only when you do something that
   needs it" gains "turn on lyrics" in its list, and a bullet says lyrics are off unless you
   turn them on. The sentence the owner's wording stands for is "Orca sends data only for things
   you start", and lyrics are something the listener starts by turning the switch on.
2. "What stays on your computer" lists the switch among the view settings and says the lyrics
   themselves are kept in memory only.
3. "What leaves your computer" has a **Lyrics** paragraph: what is sent, when, to whom, that
   lrclib.net's own policy covers what it does with it, and that no key or account is used.
4. "Your choices" says lyrics are off until turned on and how to turn them off.
5. The threat model (`docs/architecture/threat-model.md`) has a row for `lrclib.net`.

## Network records

`docs/evidence/network` has no record of a request to lrclib.net, and none is taken for this
change. The records must be taken again before 3.0.0 is published, with the switch on and a
Pod that plays a track, as the README there says for any change to what the program connects
to. Until then the threat model's row says "not yet measured". What was measured here is only
the service's answer to a few public lookups from the development machine on 2026-12-17: the
documentation's own example (200, `application/json`, a record with `syncedLyrics`), a track
that does not exist (404, `TrackNotFound`) and a search by title and artist (200, 20 records).
They read as the code expects. No test of the repository asks the service.

## What is not built or not measured

- The WebView interface has no lyrics. A listener cannot turn them on there, so a 2.5
  program that is updated shows nothing new.
- The window was never opened for this work (no window may be, on this computer): the panel,
  the button, the key presses and the movement of the list are checked in the tests and in
  pictures drawn off screen, not in `orca-native`. The wiring in `apps/native` compiles and
  has no test of its own.
- Lyrics were not looked up from the program in a real Pod with a real player, and no player
  played anything for this work. The sync of the line to the sound is the Pod's own sync and is
  not measured here.
- Pictures: laboratory states (`lyrics-on`, `lyrics-loading`, `lyrics-none`, `lyrics-off`) drawn
  off screen with the interface's `still` example, not laid over anything, because there is no
  2.5.6 picture of this panel.

## Status

Passed live (2026-12-17, native program on the owner's computer, simulated player): lyrics
turned on in the panel's switch showed "Looking for lyrics", then the panel shut and the lyrics
button went dim for the simulated track, which lrclib.net does not have. Passed live, through
Orca's own client and lookup code and the real service
(`cargo test -p orca-app lyrics::tests::live -- --ignored`): "Never Gonna Give You Up", Rick
Astley, 213 s, gave 60 synced lines and "Never gonna tell a lie and hurt you" at 55.86 s as the
line at 60 s. Passed simulation: no request after the first for a missing track, nothing sent
while off. Not tested: a live Pod with a real player, the panel drawn from a real title, the
count of requests on the wire, and the network records. The button's tooltip text is checked in
the interface tests, not seen live.

## For the owner

1. Is a first artist enough for the lookup? Tracks with several artists are asked by the first.
2. Should Orca register at lrclib.net for its own application id? Not needed now.
