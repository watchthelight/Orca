<!-- <wtl> project: orca | file: docs/evidence/e2e/two-machines.md | author: watchthelight </wtl> -->

# A Pod between two computers

Run on 2026-12-13 between 01:14 and 01:25 UTC with `scripts/e2e/two-machines.mjs`. Every number
below is copied from the file named next to it, or the text says that no file was kept.

Status: **Passed live**, 18 steps, for TIDAL hosting on one computer and Spotify joining on
another. It is the first Pod that ran between two machines. The positions are the ones the
players report. Nothing listened to the sound.

## Machines and programs

- The host's copy ran on the development machine with TIDAL 2.48.0, the guest's copy on a second
  computer with Spotify from the Microsoft Store. The link between them was direct, with a round
  trip of 75 to 79 ms. The guest's clock stood about 422 ms from the host's, and the estimate
  was sure of it to about 32 ms.
- Both copies were the embedded debug build, started with `ORCA_DEV_MANY=1` and
  `ORCA_DEV_ACCOUNTS=off`, and both players ran with the debugging port of decision 0007, so
  every track was loaded through the player's own page.
- The script reads both windows through their debugging ports, the far one through an SSH
  forward. A question to the near window and back took 1 ms, to the far one 74 ms. Readings are
  about 60 ms apart. A time below can be late by one reading, and on the guest's side by half
  of that round trip as well.
- The host's copy searched TIDAL's catalog with the development credentials. The guest's copy
  had no sign-in and so no catalog. The script named the guest's track for each item, as a
  pasted link does. How long a signed-in guest takes to find a track is not in these numbers:
  Not tested.
- The second computer has Smart App Control on, and it refused the unsigned debug build that
  carried the changes below (task result 4551, Code Integrity events 3033 and 3077). An earlier
  unsigned build of the same day had been let through. For the second and third file Smart App
  Control was turned off with the owner's word and turned on again afterwards, and the same
  build was then refused again. A build without a signature can be refused on such a computer.
  The release build is signed.
- Both players were at 1 percent volume, and were put back afterwards.

## Files

| File | What it holds |
| --- | --- |
| `two-machines-1.json` | started 01:14:02. The host's copy with the page-track and two-delay changes and the old starting guesses. The guest's copy was the earlier build, with one start delay |
| `two-machines-2.json` | started 01:21:34. Both copies with those changes and the starting guesses taken from the first file |
| `two-machines-3.json` | started 01:24:55. Both copies with one more change: a start that joins a running track is no longer learned from |

They are the script's `result.json`, unchanged.

## The third file, step by step

Milliseconds from the moment the request was sent until the first reading that showed the mark.
"Held on the Pod's position" is the follower's word `locked`: it has waited 1.5 s for the player
to settle and then found several readings in a row within the threshold of 120 ms.

| Step | Mark | Host | Guest |
| --- | --- | --- | --- |
| host creates a Pod | has a Pod code | 6412 | 3210 |
| guest asks to join with the code | the request shows | 1160 | 1215 |
| host lets the guest in | both are in the Pod | 6 | 74 |
|  | the clock estimate stands | 6 | 917 |
| host adds a track to an idle Pod, and its own player starts | the track is the current one | 5 | 109 |
|  | the player holds the track | 5 | 109 |
|  | the Pod's timeline plays | 820 | 958 |
|  | the player plays | 1572 | 109 |
|  | the player is held on the Pod's position | 3751 | 109 |
| guest names its track for the one that plays, and its player joins | the player holds the track | 164 | 247 |
|  | the player plays | 164 | 2374 |
|  | the player is held on the Pod's position | 164 | 8202 |
| guest pauses | the Pod's timeline is paused | 145 | 217 |
|  | the player is paused | 369 | 504 |
| host plays | the Pod's timeline plays | 6 | 79 |
|  | the player plays | 233 | 525 |
|  | the player is held on the Pod's position | 3255 | 3423 |
| host seeks to 1:00 | the Pod's timeline is there | 5 | 72 |
|  | the player is there | 578 | 683 |
|  | the player is held there | 3592 | 3800 |
| guest seeks to 2:00 | the Pod's timeline is there | 145 | 217 |
|  | the player is there | 732 | 914 |
|  | the player is held there | 3734 | 3863 |
| host skips to the next track | the track is the current one | 5 | 74 |
|  | the player holds the track | 906 | 769 |
|  | the Pod's timeline plays | 1255 | 1328 |
|  | the player plays | 2063 | 2040 |
|  | the player is held on the Pod's position | 4348 | 5552 |
| guest skips to the next track | the track is the current one | 146 | 218 |
|  | the player holds the track | 1054 | 771 |
|  | the Pod's timeline plays | 1257 | 1327 |
|  | the player plays | 2145 | 2071 |
|  | the player is held on the Pod's position | 4691 | 4771 |
| host pauses | the player is paused | 355 | 539 |
| guest leaves | the guest is gone | 245 | 316 |

The players against the Pod's position while nothing was asked, in milliseconds (player minus
timeline), with the number of times each follower had moved its player since the Pod began:

| Period | Host | Guest | Host moved | Guest moved |
| --- | --- | --- | --- | --- |
| 1 | 85 to 86 | 66 to 69 | 0 | 1 |
| 2 | -33 to -33 | 7 to 9 | 0 | 1 |
| 3 | -84 to -83 | 39 to 40 | 0 | 1 |
| 4 | 9 to 9 | 18 to 19 | 0 | 1 |
| 5 | -79 to -79 | -4 to -4 | 0 | 1 |

Where a start or a seek landed before the follower had judged it (`first_error_ms`): the host's
start alone +85, the guest's join -176, the resume -33 and +8, the seek to 1:00 -114 and +3, the
seek to 2:00 -84 and +40, the first change of track +9 and +18, the second -79 and -4. The only
move in the whole Pod was the guest's, after it joined the track that ran.

## Where the time goes

- **A change of track took about 2 s** until both players ran: 0.9 to 1.0 s for each player to
  load the track through its page (`load_ms`), then the start lead of 600 ms that lets the
  command reach the other side so that both press play for the same moment, then the player's
  own report that it runs. Both then stood within 80 ms of the Pod's position without being
  moved.
- **"In sync" comes about 3 s later than the sound is together.** The follower does not use a
  reading for 1.5 s after a start, and then wants readings 500 ms apart to agree. That is why
  the mark "held on the Pod's position" stands at 4.3 to 5.6 s after a change of track although
  the players started 9 and 18 ms from the timeline.
- **A pause** reached both players in 0.4 to 0.5 s, **a resume** in 0.2 to 0.5 s, **a seek** in
  0.6 to 0.9 s.
- **A player that joins a track that runs** played after 2.4 s, 176 ms behind, was moved once
  and was held after 8.2 s. That start is slower than the others on Spotify and is the one
  correction left.
- **A new Pod showed its code 6.4 s after the request**, 3.3 s after the shell had answered the
  request. What the remaining time is spent on was not looked into.

  Looked into on 2026-12-13, on the development machine alone: the Pod endpoint waits until it
  knows its relay, and only then was the code drawn, whose doorbell endpoint needs the same
  again. `cargo test -p orca-transport --test live_relay -- --ignored --nocapture` printed
  "host online: true after 4.2272437s" and "code opened (doorbell online) in 3.2603803s". The
  listener now draws the first code while the Pod endpoint finds its relay, and the same test
  printed "host online: true after 3.5488437s" and a code after 39.4 microseconds more.
  One run each, and no Pod between two computers has run with the change.

## What the three files changed

Before the first file, with no file kept: the host's TIDAL was loaded through its page and then
taken for another track and skipped, because the media controls kept the old track's length
while the page named the new one. After that was fixed the follower read the old track's
position for about 2 s after a page load and moved the player for nothing. Both are in
`crates/players/src/win/watch.rs` now: a track that the page loaded keeps the length the page
named, and its position is not passed on until the player has reported a new one.

A player has two start delays, and one learned number for both was wrong for each in turn. In
the first Pod between the two computers, with no file kept, the two players started 826 ms
apart and were both moved. The follower now learns the first start of a loaded track and a
start after a pause apart.

In the first file the guesses were still 40 ms for TIDAL's first start and 300 ms for its
resume, and the host's follower moved its player after each of its four starts. What TIDAL
took is the delay in use minus where the start landed: 420, 551 and 311 ms for the three first
starts, and 21 ms for the resume (the value learned from it, `start_delay_in_use_ms`).

In the second file the guesses were 420 ms and 40 ms, and the host's follower never moved its
player. TIDAL's first starts took 330, 330 and 310 ms and its resume 46 ms. The guest's
follower moved its player twice: after it joined the running track 185 ms behind, and at the
next change of track, which came in 201 ms ahead because it had learned from that join.

In the third file a join is not learned from, and the guest's follower moved its player once,
for the join. TIDAL's first starts took 335, 326 and 409 ms and its resume 33 ms. Spotify's
first starts took 24 and 42 ms in the second file and 22 and 26 ms in the third, its resumes
35 and 20 ms, and its joins 225, 225 and 216 ms in the three files.

After the third file the guess for TIDAL's first start was set to 330 ms, the middle of the
nine measured. No Pod has run with that guess.

Not tested here: the link route without the debugging ports, a guest that is signed in, Spotify
hosting, the release build, and what the two people hear.
