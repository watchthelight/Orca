<!-- <wtl> project: orca | file: docs/decisions/0022-who-has-a-track-before-it-is-queued.md | author: watchthelight </wtl> -->
# 0022: who has a track is asked before it is queued

- Status: accepted
- Date: 2026-12-15

## Context

A Pod learned what each person's service has for a track only after the track was in the queue:
each side looks a queued item up in its own catalog and reports it (`Action::Availability`).
Somebody adding music found out afterwards that a track could not play for a friend. The owner
asked for it the other way round (2026-12-15): "As someone searches, it should show in Orca
before it's even added to the Queue, who it's available for or not."

Whether a service has a track is something only a copy of Orca that is attached to that service
can find out, so the answer has to come from the other people's copies.

## Decision

**A question and its answers, passed on by the host.** Protocol minor 7 adds two actions and two
events. `ask { n, tracks }` names up to ten tracks (`ASK_MOST`) and a number the asker counts
up; the host tells everyone with `asked { who, n, tracks }`. Every side looks the tracks up in
its own catalog and sends `answer { asker, n, found }`, one state per track in the question's
order; the host tells everyone with `answered`. The states are the ones the queue uses:
matched, alternative, unavailable, and pending for "could not tell". The host keeps the newest
question of each person and the answers to it (`orca_session::Asks`), as every guest does. An
answer to a question that was replaced, or with another number of tracks, is not passed on. A
question with no tracks takes the older one back. Nothing of it is in the queue, the queue check
or a snapshot, and it is gone with the Pod or with the person.

**Each side answers from its catalog, and says so when it could not ask.** The engine takes the
newest question of every person, its own included, and runs the lookups through the resolver
the queue uses, two at a time and 20 seconds at most each (`crates/engine/src/asked.rs`). Work on
a question that was replaced is dropped. A catalog that cannot be asked or does not answer
gives pending, never unavailable: no answer is not a no. What a lookup finds goes into the
resolver's memory, so a track that is then queued is not looked up again.

**The page asks about the rows on show.** Add tracks asks once its rows have stood for 350 ms,
about the rows in sight that lack an answer from somebody in the Pod, ten at most, and again
after the list is moved. A row that got no answer is asked about again after 15 seconds at the
earliest. Closing the panel takes the question back. Alone in a Pod nothing is asked.

**What a row shows.** One small disc for each person, by the track's length: whole when their
service has the track (or another version of it), struck through when it does not, faint while
nothing is known. The discs are there from the first frame and only change their look, so an
answer moves nothing. The same is said in words for the pointer and the screen reader:
"Available for you and Kai. Unavailable for Sam."

**Versions.** A guest asks only a host of minor 7. A side before 2.5 skips the event, never
answers, and its disc stays faint. Nothing is said about such a side that was not measured.

## Faster, in 2.5.5

The owner, 2026-12-15: "make the 'who has' track availability check per person MUCH faster",
with five points. Measured before any of it, a Pod of three took 5.0 and 9.0 seconds to put
every mark on ten rows, and TIDAL alone took 27.6 seconds for ten full lookups one after
another (docs/evidence/e2e/who-has-timing.md). What changed:

- **A yes or a no, and nothing more.** The answer no longer goes through the lookup the queue
  uses. `Resolver::known` says what is known without asking: a track that carries this
  service's own id, one matched before, one answered in the last ten minutes. The rest is
  asked by recording code, and the first recording that carries the code is the answer. Which
  version to play, its place in its album and its cover are looked up when the track is
  queued, as before. On TIDAL that leaves out one or more requests per candidate album.
- **Several codes in one request where the service takes them.** `Catalog::by_isrcs`: TIDAL's
  web API takes up to twenty codes in `filter[isrc]` and gives one track for each (its
  reference, read on 2026-12-15, and tried: ten codes, 462 ms). Apple Music's catalog takes
  several codes with commas between them; the page's script asks for ten at a time. Spotify,
  Qobuz and YouTube Music are asked one track at a time.
- **Six questions to the catalog at a time**, where it was two, shared by every open question
  of the Pod. Only what the codes did not find is searched by text.
- **Answers as they come.** A side answers with what it knows so far and "pending" for the
  rest, and again when more is known, gathered over 100 ms so that a guest stays far inside
  the twenty actions a second the host allows. The host keeps the newest answer of a person,
  which a side of 2.5.0 does as well, so nothing in the protocol changed. The marks of a row
  change their look as each answer arrives, with the time they always had.
- **Asked at once.** The page asks when results arrive, a search, a playlist opened, another
  tab, and 150 ms after the list was moved, where it waited 350 ms for both. A row is still
  not asked about again within 15 seconds. A question takes the place of the same person's
  older one at every side, so the rows of the open question that still lack an answer go
  into the next one.

After it the same Pod of three had every mark in 0.7 to 1.0 seconds, this side's own at once,
TIDAL's in 131 to 321 ms and Spotify's arriving in three to five steps.

## Consequences

The tracks someone looks at in Add tracks, ten at a time, go to the others in the Pod, and make
their players' catalogs run lookups. The privacy policy says so. The load is bounded: one open
question per person, ten tracks, two lookups at a time, and the queue's own lookups keep their
three.

Tested in simulation: `orca-session` (`a_question_about_tracks_reaches_everyone_and_so_do_the_answers`),
`orca-engine` (`a_question_about_tracks_is_answered_from_every_catalog`, with a catalog that
lacks a track and one that cannot be asked), `apps/desktop/src/lib/whohas.test.ts`, and two test
copies with simulated players through the real engine and transport on one computer.

Against live services the question was asked once, through the command and not through the
page: a host on Apple Music's web player asked about three of its tracks with a guest on
Qobuz, and both seats answered "matched" for all three in 422 ms
(docs/evidence/e2e/apple-music.md). The marks were then read in the pages of the same two
copies, with nothing loaded or played: the host searched Apple Music for "C418" and the four
rows in sight said "Available for you and Guestie."; the guest searched Qobuz for "Snail's
House" and its four rows in sight said "Available for you and Hostie."; rows out of sight
said "Not known yet". A track that one side lacks has not been seen with live players.
