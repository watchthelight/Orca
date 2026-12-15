<!-- <wtl> project: orca | file: docs/evidence/e2e/apple-music.md | author: watchthelight </wtl> -->
# Apple Music's web player: on its own, in a Pod with Qobuz, and signed in after a restart

Run on 2026-12-15 on the development machine, on the owner's word ("use it signed in. previews
are not realistic use case"). The window is the one Orca opens: Microsoft Edge 159 in app mode
on music.apple.com, with the profile at `%LOCALAPPDATA%\org.watchthelight.orca\apple-music` and
the debugging port 43125. The page's player called itself `playback/AppleMusic-2650.5.0-external`.
The owner signed in to his own Apple account in that window, with a subscription. Nothing about
the account was read or written down.

No sound was meant to be heard. The page's volume was at 0 through Orca's own mute for every
moment a track played, Qobuz had its own volume at 0 and was muted in the Windows mixer, and
Qobuz's play queue, track, position and volume were put back afterwards. The window was never
asked for through the mixer or by the name `msedge.exe`.

## On its own, through Orca's player code

`cargo run -p orca-players --example live`, built with the real attach scripts.

| What | Signed out | Signed in |
|---|---|---|
| The page answers after `live launch apple-music` | about 1 s | 769 and 804 ms after two restarts |
| `live search apple-music "C418 Sweden"` | rows with ids, titles, artists and lengths (the last four were read) | |
| `live load` of "Twinklestar" (1514721178) at 0:20 | 1560 ms, a 90 s preview, held at 20000 ms | 3203 ms, the whole track (204000 ms), held at 20000 ms |
| `live load` of "Sweden" (1867885632) at 1:00 | | 2039 ms, 216000 ms, held at 60000 ms |
| `live play`, then `live observe` | playing, 20015 ms at the first reading | playing |
| `live seek` | 332 ms, to 45000: read 45041 ms | 478 ms, to 120500 |
| `live pause`, then `live observe` | paused | paused |

Signed out, Apple gives a preview of 90 seconds for each track. The catalog answers either way.

## In a Pod with Qobuz

`node scripts/e2e/qobuz-pod.mjs <host>,<guest> --host-player apple_music --guest-player qobuz
--muted --listen 30` against two copies of a debug build with the pages inside and the real
attach scripts: the host on Apple Music's window, signed in, the guest on the Qobuz desktop app
(8.3.0). The answers of this run are in `apple-music-pod.json` next to this file.

| Step | Took | What it showed |
|---|---|---|
| Each copy sees its player with its port | 59 ms | Apple Music and Qobuz both "connected" and reachable through their pages |
| The host creates a Pod on Apple Music, the guest joins on Qobuz | 3168 ms, 426 ms | |
| Each copy mutes its own player | 18 ms | |
| Search for "C418" in Apple Music's own catalog | 461 ms | rows with ISRCs |
| Before any is queued, the Pod is asked who has the first three | 422 ms | both seats answered "matched" for all three (docs/decisions/0022) |
| Add three tracks until the first plays on both | 2970 ms | "Mice on Venus" on both |
| The guest's match for Apple Music's three tracks | | all three found on Qobuz by ISRC, confidence 100 |
| Both followers, read twice a second for 30 s | | host on Apple Music: 59 readings, 49 to 50 ms, locked, no correction. Guest on Qobuz: 59 readings, middle 32 ms, 32 to 133 ms, locked, one correction |
| A seek to 1:30 | 2044 ms | both there: 90067 ms and 91202 ms when read |
| A skip | 2050 ms | "Subwoofer Lullaby" on both |
| The guest searches Qobuz and adds "Wet Hands" | 452 ms | the host's copy found it on Apple Music by ISRC, confidence 100 |
| A pause | 124 ms | both held |

The run before this one, with the same script and one script change less (the level kept over
a restart, below), passed the same steps with the host at 3 to 4 ms and the guest at a middle
of 43 ms, both locked.

The reported error is each player's own record of its position against the Pod's timeline.
The sound was not measured. After the run the host's view said the track was not a preview.

The page's volume and the volume of every element that was playing were read twice a second
during the run (a throwaway script, not in the repository): 147 readings, 73 of them while a
track played, all 73 at 0. The 8 readings above 0 were the first four seconds, with nothing
loaded, before the copy's mute. In the first run of the day the same reading gave 332 readings
and none above 0. The readings of the second run were lost when the window was restarted
before the reader had written them down.

## The marks in Add tracks, with both catalogs live

The same two copies in a Pod made through their commands, nothing loaded or played, the pages
read through their debugging ports. The host typed "C418" into Add tracks: 20 rows from Apple
Music with their covers drawn, and the four rows in sight carried both pictures and said
"Available for you and Guestie.". The guest typed "Snail's House": 20 rows from Qobuz, and the
four in sight said "Available for you and Hostie.". Rows further down said "Not known yet",
as rows that are not in sight are not asked about.

## Signed in after the window is closed and opened again

The request: "make sure it keeps their cookies so they stay signed in".

| What was done | What the page said afterwards |
|---|---|
| `live restart apple-music`: Orca's own close of that browser, then a new window on the same profile | authorized, no "Sign In" button |
| The same again, with the page muted by Orca | authorized, no "Sign In" button; the mute and its kept level were still there |
| The browser closed through its port, then a test copy of Orca asked to open it (`open_player`) | authorized, no "Sign In" button |

After the second of these the Pod of the table above played whole tracks, which a window that
is not signed in cannot.

Not tested: an update of Orca over the profile (the folder is beside Orca's data and no step of
an update touches it, by reading the code, not by a run), a restart of the computer, and a
sign-in that Apple ends from its side.

## It opens behind Orca

`scripts/probes/foreground-watch.ps1 -Seconds 16 -Order orca-real,msedge`, a test copy of Orca
with the keyboard, the window closed first and `open_player` asked about 2.6 s in: the keyboard
never left the copy in the 16 s, and at the end an Edge window stood right behind it. Nothing
played.

## Four faults these runs found, and their fixes

- A hidden page did not start. With the window behind a full-screen one the first load through
  Orca ended with "the page did not open the track in time": the element that plays the sound
  stayed at `readyState` 0 and the player at "loading" for as long as the page was hidden, and
  played a second after the browser was asked to treat the page as one on show. Orca now asks
  that on the connection that loads, plays or seeks (`as_on_show` in
  `crates/players/src/attach/cdp.rs`), for YouTube Music's page too. YouTube Music has not been
  run again since this change.
- A preview of 90 seconds was taken for another track ("length is 90000 ms, wanted 215500
  ms"). `verify` in `crates/players/src/matching.rs` now knows 90 s beside 30 and 60.
- The first Pod skipped its own tracks. The script that reports the player had been changed to
  read the track's length from the element that plays (215548 ms) while the loading script
  gives the player's figure (216000 ms). Orca tells one track from another by title, artists
  and length, so it saw another track, took that for the listener skipping, and went through
  the three tracks in a row; the followers read 223 ms (host, never locked) and -291 ms. The
  length is the player's figure in both scripts again, and only the place comes from the
  element.
- A window closed while muted came back silent. The player keeps its volume over a restart of
  its window and the level to go back to was kept in the page's memory, which a restart
  empties. The level is kept in the page's own storage now, and a page that is found muted
  that way while Orca holds no mute is unmuted (`left_muted` in
  `crates/players/src/win/web.rs`). Checked: muted at a kept level of 0.4, restarted, volume 0
  and the level still kept; a Pod started on it from a test copy, volume 0.4 and nothing kept.

## Status

Passed live: Apple Music's web player signed in, on its own and as the host of a Pod with a
guest on Qobuz, and signed in after its window was closed and opened again three times.

Not tested: Apple Music as a guest, a Pod with Spotify, TIDAL or YouTube Music, a listener
without a subscription in a Pod (the preview was only run on its own), an advertisement or
anything else Apple may put before a track, Chrome in place of Edge, Windows 10, a track that
one side lacks, and the playing track as Orca's own pages show it (while tracks played the
pages stood at the first-start screens and were driven through their commands).
