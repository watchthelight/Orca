<!-- <wtl> project: orca | file: docs/evidence/e2e/player-window.md | author: watchthelight </wtl> -->

# The player's window at a track change (2026-12-15)

## The report

A listener on Spotify, just updated to 2.2.0, in the owner's Pod: "i have spotify minimized but
when the song changes it brings spotify up". It did not happen on the owner's PC.

## What it is

Orca loads a track in one of two ways (`crates/players/src/win/player.rs`, `load_inner`):

- Through the player's own page, where the player was started by Orca with its debugging port
  (docs/decisions/0007-attach-to-the-players.md). Nothing about the window changes.
- Through the player's link (`spotify:track:...`, `tidal://track/...`), where the player was
  started some other way: by hand, or by Windows at sign-in. Spotify answers a link by
  bringing its window up and taking the focus. That is the only place in a track change
  where a window is touched: nothing in the attach layer activates one, and YouTube Music
  has no link, only its page.

That is the difference between the two computers. The owner's Spotify is started by Orca. A
Spotify that starts with Windows never has the port, so every track of a Pod went through the
link. Orca did put a window back that had been minimized, but only after the whole load, and
a window that had been closed to the notification area was hidden, not minimized, so it was
not on the list and stayed up.

## What changed

- While a link is being opened the player's windows are watched every 30 ms, and one that
  was out of sight is put back the moment it comes up, with the focus (`WindowKeeper`). The
  focus goes back also when the player takes it without coming up.
- A hidden window counts. When it comes up it goes to the taskbar and not back into hiding:
  the player thinks it is on show, and a window hidden behind its back could be one its own
  icon no longer brings up.
- A window that was on show before the load is left alone, as before.

The same code serves TIDAL's link. YouTube Music is not touched by any of it.

The window still moves for a moment on the link's way. Only the page's way leaves it alone
altogether: "Restart Spotify" under the player on Home starts it with the port.

## Measured

On the owner's PC, Spotify 1.3.13.2972 (the installed one, not from the Store), started
without the port and minimized, the laptop's output muted. One track loaded with
`cargo run -p orca-players --example live -- load spotify <id> 0 0`, the real scripts built
in, while `scripts/probes/player-windows.ps1 -Program Spotify -Seconds 22 -EveryMs 5` wrote
down every change of the window.

| Build | Window up | Focus |
| --- | --- | --- |
| 2.2.0's code | 1353 ms, until the load was over | with Spotify all that time |
| with the watch, three loads | not seen up; 15 ms; 32 ms | back with the window |

With the window hidden first (`ShowWindow` with SW_HIDE on the minimized window, to stand in
for a close to the notification area), one load: the window came back minimized with the
focus, was up for 61 ms, and ended on the taskbar with the focus given back.

Every load ended on the wanted track, paused, and gave the focus back
(`focus_restored: Some(true)`).

## Status

- A minimized Spotify from the installer, link's way: Passed live on the owner's PC.
- A Spotify closed to the notification area: Passed simulation. The owner's Spotify quits
  when its window is closed, so the window was hidden from outside instead.
- Spotify from the Microsoft Store: Not tested, none is installed here.
- TIDAL's link: Not tested.
- In a Pod, with a listener whose player starts with Windows: Not tested.
- `window_tests` in `crates/players/src/win/player.rs` hold the rule with a window of the
  test's own: hidden before and up now goes to the taskbar, minimized before goes down
  again, on show before is left alone.

After the runs the owner's Spotify was put back: started with the port, minimized, paused on
the track and at the place it had, its own volume and the mixer as they were.
