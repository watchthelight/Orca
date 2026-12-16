<!-- <wtl> project: orca | file: docs/decisions/0021-qobuz-through-its-page.md | author: watchthelight </wtl> -->
# 0021: Qobuz through the page of its desktop app

Status: accepted on 2026-12-15, on branch `qobuz`. On the owner's word of that day:

> "Qobuz, full support. Build Qobuz as a player the same way the others work: attach to the
> Qobuz desktop app (debug port, app attachment, or another method that works). The Qobuz
> desktop app is installed and running on this PC, signed in on a one-month free trial. You may
> use this live laptop to test it. Carry it through to the same level as Spotify, TIDAL and
> YouTube Music: play, pause, seek, skip, queue, track lookup to and from the other players,
> and a mixed Pod."

## What the app is

Read on Qobuz 8.3.0-b028 from qobuz.com on 2026-12-15 (Electron 32.3.3, Chrome 128):

- An Electron program installed under `%LOCALAPPDATA%\Qobuz`. `Qobuz.exe` in that folder starts
  the newest version beside it and passes its arguments on. One copy runs at a time.
- Started with `--remote-debugging-port` it opens the port on the loopback address. Its one
  page is a file of the program, `.../resources/app/app.html`, and the browser names itself
  with `Qobuz/` in its user agent.
- It lists no session in the Windows media controls, so nothing of it can be watched there.
- Its link scheme `qobuzapp://` opens pages of the app and cannot load a track.
- Its sound plays from `Qobuz.exe`, which has its own entry in the Windows mixer.

So the page is the only way in, as for YouTube Music (decision 0020), and the mixer is there for
the mute, as for Spotify and TIDAL.

## How Orca starts it

`orca_players::launch` starts `%LOCALAPPDATA%\Qobuz\Qobuz.exe` with
`--remote-debugging-port=43124`. A Qobuz that runs already is left alone. One that runs without
the port cannot be asked anything: Orca shows it as running and offers "Restart", which ends
`Qobuz.exe` and starts it again with the port, on the listener's press, as for Spotify and
TIDAL. The listener's sign-in is the app's own and Orca never sees it.

## The app's own functions

Spotify and TIDAL leave their player and catalog functions where a script in the page can name
them. Qobuz keeps its own inside its bundle. One thing is new here, and it is why this record
exists apart from the port number:

1. A script in the page returns one function every state of the app has, the `getState` of its
   store (found from the page's root element, as the other scripts find theirs).
2. Orca asks the debugging port which variables that function closes over
   (`Runtime.getProperties`, the same list a developer sees in the browser's own tools).
3. Orca calls the script once for each object among them (`Runtime.callFunctionOn`), and the
   script keeps the one that is the app's table of loaded modules as a variable of the page.

The table is the app's own, and it stays in the app's own page. Over the port come only the
names and kinds of the variables, which the protocol lists. The other scripts then look up the
app's functions in the table by what they are called (`play`, `pause`,
`setCurrentTrackPosition`, `setVolume`, `replacePlayqueue`, `searchTracks`, `getTrack`), never
by where they sit in the bundle, which moves with every version. A version of the app that
names them differently is refused with a reason, and nothing is pressed.

This is `Page::hand_over` in `crates/players/src/attach/cdp.rs` and `hand_modules` in
`crates/players/src/attach/mod.rs`. It is done when a script says the table is missing: after
the app starts, and after the app loads its page again.

## What Orca does through the page

Four scripts, closed like the other players' (`crates/players/src/attach/qobuz*.js`, the real
ones in the private Orca-attach repository):

| Script | What it does | What the app does for it |
|---|---|---|
| `qobuz-modules.js` | the three steps above | nothing: it only finds and keeps the table |
| `qobuz.js` | load one track, held paused at a place | its own "replace the play queue" action with that one track, as pressing play on the track's row in its album does; its pause and its seek |
| `qobuz-control.js` | play, pause, seek, volume, and what the player bar shows | its own actions; its own reading of the output's volume |
| `qobuz-catalog.js` | search among tracks; one track by its id | its own catalog request functions, without touching the search field or the page on show |

The scripts return whether a request worked, the volume, and for a track its id, title,
version, artists, album, length, position, ISRC, year and cover address. Nothing else is read:
no cookie, no token, no account detail. The store's `user` and `session` parts and the app's
files on disk are not read. Orca itself sends nothing to Qobuz: the app asks its own service,
as it does for its own search field. A Qobuz track id is a number of up to 15 digits.

Two things a listener should know, and the app shows both:

- A load replaces the app's play queue with the one track, as the queue is replaced when a
  listener presses play inside an album. The queue the listener had before is not put back.
- A track Orca loads is in the app's listening history, like any track the app plays.

## Sound

The app starts a track it is given and is paused a moment later. Orca mutes `Qobuz.exe` in the
Windows mixer before the request and puts every session back as it was once the track is seen
paused (`crates/players/src/win/qobuz.rs`), with the same note on disk as for Spotify and TIDAL
for a run that is ended in between. The listener's own mute in Orca is the mixer's too.

The app writes its position down about every ten seconds, with the time it did. The control
script carries the position forward from that, and Orca asks four times a second.

The app's own seek goes to a whole second: it rounds the place it is given before it tells its
sound engine. A playing track is therefore sent to the next whole second at the moment it
ought to be there, which takes up to a second (`timed_seek`). A paused one goes to the nearest
whole second, and the follower puts it right once it plays.

## Links, matching, covers

- `https://open.qobuz.com/track/<id>` and `https://play.qobuz.com/track/<id>` are read as Qobuz
  tracks (`crates/catalog/src/link.rs`).
- Qobuz's rows carry the ISRC, and its search finds a recording by its ISRC written out, so a
  track from another service is found by its code first and by its text otherwise, as the
  resolver does for every pair.
- Covers come from `static.qobuz.com`, which joins the hosts covers are fetched from.

A side older than 2.5 reads a Qobuz track's service as "Another player" and finds the track by
its text.

## Measured

On the development machine on 2026-12-15, Qobuz 8.3.0-b028 signed in on a trial, the app muted
in the mixer and its own volume at 0 for the run, through `crates/players/examples/live.rs`:

- `attached qobuz`: the page answers. The table of modules was handed over by Orca itself
  (3353 modules), also with the scripts in their obfuscated form.
- `load qobuz 124039560 x 30000`: loaded in 2.36 s, paused at 30000 ms, title, artist, album
  and length as expected; the mixer entry was muted before and after, as it had been set.
- `seek qobuz 90000`: confirmed in 6 ms. `play`, four seconds, `pause`: playing from 90049 ms,
  paused at 95420 ms 5.4 s later.
- `volume qobuz 0` and back to 1: read back as set.
- `search qobuz "C418 Sweden"`: three rows with ids, artists and lengths; the app's search
  field was untouched.

The listener's queue of 30 tracks, track, position and volume were put back afterwards by hand
through the page.

A Pod with the host on Qobuz and a guest on Spotify, both on that machine and both silent,
passed all twelve steps of `scripts/e2e/qobuz-pod.mjs`: tracks matched in both directions, the
host's follower at 34 ms, a seek, a skip and a pause followed by both.
docs/evidence/e2e/qobuz.md has the numbers and the two faults the run found.
