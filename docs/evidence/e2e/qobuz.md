<!-- <wtl> project: orca | file: docs/evidence/e2e/qobuz.md | author: watchthelight </wtl> -->
# Qobuz in a Pod with Spotify, on the development machine

Run on 2026-12-15 with `scripts/e2e/qobuz-pod.mjs` against two copies of a debug build with the
pages inside and the real attach scripts, both on the development machine: the host on the
Qobuz desktop app (8.3.0-b028, signed in on a trial), the guest on the Spotify desktop app.
Both players had their own volume at 0 and were muted in the Windows mixer for the run, and
their tracks, positions, volumes and Qobuz's play queue were put back afterwards. The answers
are in `qobuz-pod.json` next to this file.

| Step | Took | What it showed |
|---|---|---|
| Each copy sees its player with its port | 843 ms | Qobuz and Spotify both "connected" and reachable through their pages |
| The host creates a Pod on Qobuz, the guest joins on Spotify | 3144 ms, 436 ms | |
| Search for "C418" in Qobuz's own catalog | 7 ms | ten rows with ISRCs. The app answered from its own memory of an earlier run; a search it had not made before took 380 ms, timed inside its page |
| Add three tracks until the first plays on both | 1384 ms | "Subwoofer Lullaby" on both |
| The guest's match for Qobuz's three tracks | | all three found on Spotify by ISRC, confidence 100 |
| Both followers, read twice a second for 30 s | | host on Qobuz: 59 readings, middle 34 ms, 33 to 137 ms, locked, one correction. Guest on Spotify: 59 readings, -1 to 1 ms, locked, no correction |
| A seek to 1:30 | 2445 ms | both there: 91233 ms and 90183 ms when read |
| A skip | 1232 ms | "Mice on Venus" on both |
| The guest searches Spotify and adds "Wet Hands" | 934 ms | Spotify's row has no ISRC; the host's copy found it on Qobuz by its text, confidence 95 |
| A pause | 122 ms | both held |

The reported error is the player's own record of its position against the Pod's timeline. The
sound was not measured.

## Two faults this run found, and their fixes

The first two runs of the same script passed every step and showed the host's follower at a
steady 134 and 141 ms with two corrections that changed nothing.

- The page watcher published a new position only when it was more than 400 ms from the last
  one carried forward, so the follower never saw what a correction of 140 ms did. It is 60 ms
  now, for YouTube Music too (`crates/players/src/win/youtube_music.rs`). YouTube Music has not
  been run again since this change.
- The Qobuz app's own seek goes to a whole second: it rounds the place it is given before it
  tells its sound engine (its own conversion function, read in the page: 3374 becomes 3 and
  11950 becomes 12). A third run, with the first fix only, showed corrections landing up to
  759 ms off. Orca now sends a playing track to the next whole second at the moment it ought to
  be there (`timed_seek` in `crates/players/src/win/qobuz.rs`). A host alone on Qobuz then held
  34 to 35 ms for 35 s after one correction, and the fourth run of the Pod is the table above.

The app's own record of its position was checked on its own first: it is written about every
ten seconds, and carried forward from its time stamp it was 16 ms and 10 ms off at the next
two writings.

Status: Passed live (Qobuz with Spotify, one computer). Not tested: a Pod between Qobuz and
TIDAL or YouTube Music, two computers, a Qobuz account without a subscription, the released
(obfuscated and signed) program in a Pod, and a Qobuz that restarts in the middle of a Pod.
