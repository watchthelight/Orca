<!-- <wtl> project: orca | file: docs/evidence/e2e/lookup-while-starting.md | author: watchthelight </wtl> -->
# A track called unavailable while the player was starting

The owner's report of 2026-12-15, in a Pod on 2.2.0: he hosted on YouTube Music, a guest was on
Spotify, and "Twinklestar" by Snail's House stood in the queue as "Track unavailable" for the
guest. Spotify has the track (`7lXPGJoT9sPDvlSur02LiE`, album Twinklestar).

Everything below was measured on the owner's PC on his word ("Test on Bash's real PC"), with
the real attach scripts. Nothing was played, loaded or paused: only the players' own search
was asked, through `scripts/probes/cross-match.mjs` and `cargo run -p orca-players --example
live`. Spotify was not running before; it was started for the test with its volume untouched
and closed again after. The YouTube Music window was the one the owner's own Pod was in: it was
asked for search results and nothing else. The guest's computer was not looked at.

## What it was not

The search and the matcher. Orca looks a track up on the other service by its title and first
artist, and scores what comes back (`crates/catalog/src/matching.rs`).

| Asked | Answer |
| --- | --- |
| YouTube Music, the track by its id | "Twinklestar", Snail's House, album Twinklestar, 3:24 |
| The artist's apostrophe on both services | U+0027, the plain one |
| Spotify, "Twinklestar Snail's House" (what Orca searches) | the track first of 10, 3:23 |
| The same with a typographic apostrophe, and with none | the track first of 10 both times |
| The matcher on the two | Matched, 95 |

Thirteen tracks from YouTube Music against Spotify in one run of the probe, this one among
them, nine by artists or with titles that carry an apostrophe (Snail's House twice, Guns N'
Roses, D'Angelo, Jane's Addiction, The B-52's, Rag'n'Bone Man, Plain White T's in a title,
"Don't Stop Me Now"): 13 of 13 Matched, 92 to 95, the track taken in the first place of
Spotify's answer for eleven and in the third for two.

Whether the guest's country has the track was not checked: that can only be seen from the
guest's account.

## What it was

A player that is starting. Its port opens before its page is there, and its page before the
services in it. `live starting spotify "Twinklestar Snail's House" 22`, started two seconds
before Spotify 1.3.13:

| After | What the lookup got |
| --- | --- |
| 0.4 s | the player has no debugging port open |
| 4.3 s | refused: the services of the app were not found |
| 10.9 s | 5 tracks, "Twinklestar" first |

A run of the script alone, straight through the port, also met a page with no body yet, which
threw (`TypeError: Cannot read properties of null`), 0.1 s after the port opened.

2.2.0 took the refusal and the throw as an answer: the track was unavailable, the Pod was told
so, the failure was remembered for five minutes and the lookup was not made again. A closed
port it did ask about again, but three times in 18 seconds and then never. So whatever stood in
the queue when the guest joined, with Spotify opening at that moment, could stay unavailable
for the whole Pod, and tracks added later matched. That fits the report: one track, the one
that was there first. It is the likely cause and not a proven one.

## What was changed

- A page that could not be asked or did not get to answer has not said no: a closed port, a
  page that throws, a service that "was not found" or "did not answer", no answer in time
  (`AttachError::unanswered`, `lookup_error` in the shell). A refusal that names a shape this
  version does not know stays an end.
- A lookup with no answer leaves the item as one that is being looked for. Neither side is
  told that the track is unavailable. It is asked again after 3, 6, 9, 12 and then every 15
  seconds, and once a minute after the tenth try, for as long as the item is in the queue
  (`crates/engine/src/library.rs`). Resync asks at once.
- A side with no catalog at all is as before: unavailable, and its listener names the track
  by hand.

Tests: `a_player_that_is_still_starting_is_asked_until_it_answers` (two engines, the guest's
catalog without an answer for 40 s: never unavailable on either side, then found and played in
time), `a_player_that_is_starting_has_not_said_no`, `an_answer_of_an_unknown_shape_is_an_end`,
the two in `crates/players/src/attach/cdp.rs`, and the pace in `again_tests`.

## The report played through on real players, 2026-12-15

On the owner's word after 2.3.0 ("Verify the YouTube Music to Spotify lookup with
"Twinklestar" by Snail's House ... Test it on the current build, and fix the match if it still
fails"), `scripts/e2e/late-player.mjs` on his PC: two copies of a debug build of the branch
that follows 2.3.0, with the pages inside and the real attach scripts, the host on YouTube
Music (signed out) and the guest on Spotify, which was closed when the guest joined. The
answers are in `late-player.json` next to this file.

| Step | Took | What it showed |
| --- | --- | --- |
| A Pod on YouTube Music, the guest joins with Spotify closed | 3630 ms | |
| The host searches "Twinklestar Snail's House" and adds "Twinklestar" | 546 ms | YouTube Music's `HG9LBokBFyk`, 3:24 |
| The guest's answer for it, read for ten seconds on both copies | | being looked for on both. Never unavailable |
| The guest's copy starts Spotify | 10666 ms | found, on both copies, 25.1 s after the run began |
| Both play it | 4602 ms | no advertisement in front of it this time; followers at 47 ms (locked) and 67 ms four seconds in |
| A pause | 6 ms | both held |

A released 2.3.0 cannot run twice on one computer, so the build was the branch's. The lookup
code is the same as in 2.3.0.

Sound: this is the second run. The first one, made before the script held Orca's own mute for
the guest, passed the same steps and was heard: Spotify had been set to 0 and then closed by
force, did not keep the 0, had no entry in the mixer to mute while it was closed, and played
the track for about four seconds at its old level. In the second run Spotify's mixer entry
read muted while the track played. After the first run Spotify's level in the mixer read 0.06
where it had been 0.79; it was put back, and what wrote it was not found.

Status: the cause Passed live on the owner's PC (the three answers further up, by the
program's own lookup). The fix Passed live (YouTube Music with Spotify, one computer, Spotify
started after the track was added). Not tested: the guest on a second computer, a guest whose
country does not have the track, and the released program.

In 2.2.0 the way out is to wait five minutes and press Resync, or to add the track again then.
