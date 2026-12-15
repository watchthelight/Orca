<!-- <wtl> project: orca | file: docs/evidence/e2e/three-services.md | author: watchthelight </wtl> -->
# A Pod on YouTube Music, Spotify and TIDAL

Script: `scripts/e2e/three-services.mjs`. Three copies of a debug build with the pages inside and
the real attach scripts, on the owner's PC on his word of 2026-12-15 ("You can just test on my
real PC"). The host played on YouTube Music (Edge app window, signed out, so with ads), one guest
on the Spotify app, one on the TIDAL app (both signed in). Every player was at its own volume 0
and muted in the mixer for the whole run; tracks, positions and volumes were put back after.

## Run of 2026-12-15, after the two fixes below

| Step | Result |
| --- | --- |
| Host search on YouTube Music, "C418 Sweden" | 3 tracks |
| Matches (YouTube Music, Spotify, TIDAL) | Sweden, Living Mice, Haggstrom: matched on all three |
| First track playing on all three | 32268 ms, behind one ad (host in an ad from 5.4 s to 36.1 s, seen by the Pod) |
| Followers over 30 s | all locked, 0 corrections; Spotify -2 ms median, TIDAL 27 ms median |
| Skip | next track on all three in 1234 ms |
| Pause | all three paused |

Status: Passed live.

## What the first runs found

1. TIDAL marked two of three tracks unavailable although its catalog has them (a direct search
   found both at the same length). The first track was loading in TIDAL while the other two were
   looked up, and a lookup that gets no answer was kept as a "no" for good. Now a page that
   times out or says its service did not answer counts as no answer (`CatalogError::passes`),
   is not remembered as a failure, and the engine asks again 3, 6 and 9 s later
   (`crates/engine/src/library.rs`, `AGAIN_US`). The run above matched all three on TIDAL; the
   lateness itself was not reproduced on purpose, so the retry is not shown firing.
2. With the private scripts checked out with Windows line endings, every YouTube Music search
   failed with "SyntaxError: Unexpected identifier 'none'": `script_body` counted one byte per
   line ending and cut the script inside its comment. It now counts the real endings; a test
   holds both kinds. Release builds were not affected (their scripts come through Linux).
