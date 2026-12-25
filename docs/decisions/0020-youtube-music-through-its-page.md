<!-- <wtl> project: orca | file: docs/decisions/0020-youtube-music-through-its-page.md | author: watchthelight </wtl> -->
# 0020: YouTube Music through its page, in an Edge window of Orca's

Status: accepted on 2026-12-15 and carried out the same day, on branch `youtube-music`. On the
owner's word of that day:

> "work meticulously until support for YouTube Music is properly added to Orca, either through a
> browser extension or by attaching to the browser, the way Orca attaches to Spotify."

and, about the advertisements a listener without Premium hears before a track:

> "Or make the UI intuitively show the other members that we're waiting on an ad to finish as
> well for non premium podders"

## Why the browser and not an extension

YouTube Music has no desktop program. Its "app" is the web page installed as an app window. An
extension would have to be installed by every listener in their own browser, published in two
stores, and would need a channel of its own to Orca. Attaching needs nothing from the listener:
Orca opens the page itself, the way it starts Spotify and TIDAL with a debugging port (decision
0007), and the scripts that already ask those players' pages (decisions 0009 and 0011) ask this
page too.

## How Orca opens it

`orca_players::launch` starts Microsoft Edge, which every Windows 10 and 11 has, or else Google
Chrome, with:

- `--app=https://music.youtube.com/`: a window of its own, without tabs or an address bar;
- `--user-data-dir=%LOCALAPPDATA%\org.watchthelight.orca\youtube-music`: a browser profile of
  its own. A browser that runs already would otherwise take the request into its own window and
  drop the port, and Edge and Chrome refuse the port on a listener's everyday profile;
- `--remote-debugging-port=43123` on the loopback address only;
- `--autoplay-policy=no-user-gesture-required`: the window is a player that Orca presses play on.
  Without it, a page nobody clicked in left the track loaded and not started (seen in the test
  machine on 2026-12-15);
- `--no-first-run`, `--no-default-browser-check`.

The listener signs in to their Google account in that window, once, if they want Premium or
their own recommendations. Orca never sees the sign-in: it lives in the window's profile.

"Restart" closes only the player tab through its own port (`Page.close`). The
2026-12-20 audit found that `Browser.close` also ended unrelated tabs in the same
profile. Orca now waits for the player tab to disappear before reopening it in
the same profile. If several player tabs match, close the extras before trying
again. Apple Music and SoundCloud use the same restart path.

## What Orca does through the page

Three scripts, closed like the other players' (`crates/players/src/attach/youtube-music*.js`,
the real ones in the private Orca-attach repository):

| Script | What it does | What the page does for it |
|---|---|---|
| `youtube-music.js` | load one track, held paused at a place | the page's own navigation event, as a click on a search result; the player's pause and seek |
| `youtube-music-control.js` | play, pause, seek, volume, mute, and what the player bar shows | the player's methods; the player bar's own volume method, so the slider follows |
| `youtube-music-catalog.js` | search among songs; one track by its id | the page's own request function, with the "Songs" filter the page's chip sends |

The load mutes the page's own player before it opens a track and mutes and pauses the track at
its first frame, then puts the mute back. A track is never heard on its way to its place.

Nothing goes through the Windows mixer or the media controls for YouTube Music. Its sound plays
from the browser, whose mixer entry and media session other pages of the same browser can share,
so the page itself is watched, four times a second (`crates/players/src/win/web.rs`).
The one exception is the cover the media controls hand Windows, which is read only when its
title is the track's (`MSEdge.music.youtube.com_`, the name Edge gives an app window).

The scripts return whether a request worked, the volume, the mute, and for a track its id,
title, artists, album, length, position and cover. No cookie, token or account detail is read,
and Orca itself sends nothing to YouTube: the page asks its own service, as for its own search
field. A YouTube Music id is the YouTube video id, 11 letters, digits, `-` and `_`.

Links: `music.youtube.com/watch?v=`, `www.youtube.com/watch?v=`, `m.youtube.com/watch?v=` and
`youtu.be/` are read as YouTube Music tracks (`crates/catalog/src/link.rs`).

## Advertisements

Without Premium, YouTube Music plays one or two advertisements in front of many tracks. Orca
does not skip, shorten or mute them: they are the page's, and are heard as the page means them.

- The load waits for them, up to five and a half minutes, and holds the track paused behind
  them. Until 3.1.53 it was 70 s, and the side gave the load up after 30 s all the same. One
  advertisement of 190 s was seen on 2026-12-25.
- The side whose player plays one says so to the Pod (protocol minor 6, `Action::Advert`), and
  the host tells everyone (`Event::Advert`).
- The host waits up to five minutes more than its usual 15 s for a side whose advertisement
  plays, so the Pod starts together. When it is over, that side has its usual time again to
  load the track. The host can press "Start anyway" beside the line about the advertisement:
  the track starts for those who hold it, and the other side joins where the Pod is.
- Every screen shows it: "Playing an ad" under that person's name, and "Waiting for an ad to
  finish for Sam." beside End Pod.

A guest tells only a host of minor 6 (Orca 2.2); an older host would call the word invalid. A
side older than 2.2 reads a YouTube Music track's service as "Another player" and finds the
track by its text.

## Mute and volume

Until 3.1.53 Orca's mute pressed the page's own. The browser pauses a page that is muted and
hidden, so a host who was muted with the window minimized never got going (measured
2026-12-25). Orca's mute is now the page's player at level 0. The browser keeps such a page
playing, and the slider stays where the listener had it. The page keeps two marks of Orca's for
this, one for the mute and one for a load under way, as variables that go with the page. A mute
the listener presses in the page stays the page's, and pauses it when the window is minimized.

The volume Orca shows is the page's slider. Until 3.1.53 it read the level of the player
behind it, which is another number (9 for a slider at 31), so a volume that was read and written
back came out quieter. A page whose layout has no slider is read by the level of its player.

## Measured

`scripts/e2e/youtube-music-in-vm.mjs` in the test machine on 2026-12-15, YouTube Music signed
out (with advertisements), the host on YouTube Music and a guest on the simulated player:
Orca opened the window itself; the Pod started 48 s after the add, behind two advertisements
that both sides were told of for 46 s; the host's follower was locked for 30 s at 80 ms reported
error (58 readings, 80 to 81 ms), with no correction; a skip took 1.3 s; pause and play held.
docs/evidence/e2e/youtube-music.md has the numbers.

Not tested: a Pod between YouTube Music and Spotify or TIDAL on real players (matching across
services by text, which the resolver does for every pair), Chrome instead of Edge, and
Windows 10. A signed-in Premium window hosted a Pod with a simulated guest on 2026-12-25
(PROJECT_STATE.md, "YouTube Music live run").
