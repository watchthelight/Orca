<!-- <wtl> project: orca | file: docs/evidence/e2e/open-behind.md | author: watchthelight </wtl> -->
# A player Orca starts opens behind it

The owner's request of 2026-12-15: "Is it possible to have it launch the music apps BEHIND
orca, so people dont waste a click minimizing the streaming service?" and "Test with all four
players on this PC."

Measured on his PC that day with `scripts/probes/foreground-watch.ps1 -Seconds 16`, which writes
down every change of the window that has the keyboard and the order of the windows at the end.
One test copy of Orca (a debug build with the pages inside) had the keyboard, each player was
closed first, and the copy was asked to open it (`open_player`) about 2.6 s after the probe
began. Nothing played. Spotify 1.3.13, TIDAL 2.48, Qobuz 8.3.0, YouTube Music in Edge 159.

## Before

| Player | The keyboard went to the player | At the end |
| --- | --- | --- |
| Spotify | at 3218 ms, and stayed | Spotify in front of Orca |
| Qobuz | at 4155 ms, and stayed | Qobuz in front of Orca |
| TIDAL | at 5651 ms, and stayed | TIDAL in front of Orca |
| YouTube Music | at 3075 ms, and stayed | its window in front of Orca |

## After

The program is asked to show its first window without making it the active one, and a watch
puts the player's window behind the window that had the keyboard and gives the keyboard back
when the player takes it anyway (`keep_behind` in `crates/players/src/win/discover.rs`).

| Player | The keyboard was away | At the end |
| --- | --- | --- |
| Qobuz | from 3655 to 3703 ms: 48 ms | Orca in front, Qobuz right behind it |
| TIDAL | from 4610 to 4628 ms: 18 ms | Orca in front, TIDAL right behind it |
| YouTube Music | from 3088 to 3107 ms: 19 ms | Orca in front, its window right behind it |
| Spotify, second run | from 3308 to 3365 ms: 57 ms | Spotify behind the window that had the keyboard |
| Spotify, first run | from 3276 ms to the end of the probe | Spotify in front of Orca |

All four take the keyboard although they were asked not to: the request alone is not enough
for any of them.

Three things the runs showed:

- Spotify's first run failed. Spotify had been closed for the first time in that session and
  started cold; the watch asked for the keyboard 86 times in four seconds and did not get it,
  and then stopped. What Spotify did in that time was not found. The watch now goes on asking
  for as long as the player has the keyboard, for up to 25 s after the start, and asks a second
  way where the first is refused. That change has not been run against a cold Spotify: the
  owner's own Orca was started on the machine in the meantime and his players were left alone.
- In Spotify's second run the owner had just opened his own Orca, which had the keyboard when
  Spotify came up. The keyboard went back to that window and not to the test copy, which is
  what the watch is meant to do: it follows whoever had the keyboard last.
- YouTube Music's first run changed nothing. Edge hands over to a process of its own and
  ends, so the window did not belong to the process Orca had started. Its windows are now
  found through the processes that descend from the one Orca started
  (`process_tree` in `crates/players/src/win/raw.rs`), and the second run is the row above.

Status: Passed live for Qobuz, TIDAL and YouTube Music. Partially supported for Spotify: one
run of two, with the change made for the failed one Not tested. Not tested: a restart from
Orca ("Restart" closes the player and goes the same way), a player that Windows opens through
its link scheme because its program was not found, Chrome in place of Edge, and Windows 10.
