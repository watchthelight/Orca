<!-- <wtl> project: orca | file: docs/decisions/0023-apple-music-through-its-page.md | author: watchthelight </wtl> -->
# 0023: Apple Music through its web player, in an Edge window of Orca's

Status: accepted on 2026-12-15 and carried out the same day, on branch `qobuz`. On the owner's
word of that day:

> "I also want to add Apple Music web player support similarly to how we did YouTube Music but
> make sure it keeps their cookies so they stay signed in"

and, when the first test ran signed out: "use it signed in. previews are not realistic use case".

## What it is

Apple Music's web player (music.apple.com) is a fifth player. It is built the way YouTube
Music's is (docs/decisions/0020-youtube-music-through-its-page.md): Orca opens the page in
Microsoft Edge in app mode, or else Google Chrome, with a browser profile of its own and a
debugging port on the loopback address (43125), and three scripts ask the page what the
listener's own clicks ask it. `orca_players::WebPlayer` is the one player for both pages.

## The profile is kept, so the listener stays signed in

The window runs with `--user-data-dir=%LOCALAPPDATA%\org.watchthelight.orca\apple-music`. That
folder is beside Orca's data and not inside the program: closing Orca, starting it again and
updating it leave it alone (an update replaces `Orca.exe`). The sign-in to Apple lives in that
profile as the browser stores it, cookies and site storage, and nowhere else. Orca never sees
it: no cookie, token or account detail is read through the port, and none of the three scripts
asks the page for the listener's token or name. YouTube Music's window has its own folder, so
the two never share a sign-in.

Orca closes that window only through the browser's own close (`Browser.close` on the port),
which writes what the browser keeps before it ends. It is never ended by force: a browser that
is killed can lose a sign-in made in its last half minute.

## What the scripts do

All three find the page's player, its MusicKit instance, and check what they rely on.

- `apple-music-catalog.js`: a text search for songs, one song by its id, and the songs that
  carry one recording code. Apple's catalog answers a code (ISRC) exactly, so a search text
  that is a code is asked as one, and a track from another service is found by its recording
  and not by its words. It asks in the page's own storefront, and leaves out a song the
  catalog lists without the means to play it there. It works signed out.
- `apple-music.js`: puts one song into the player's queue, plays it with the page's volume at
  0 until its first moment has played (the player fetches the sound only when told to play),
  pauses it, moves it to the wanted place and puts the volume back.
- `apple-music-control.js`: play, pause, seek, volume, mute, and what the player shows. The
  player tells its place in whole seconds; the element that plays the sound has it to the
  millisecond, and the place is read from it where its length and place agree with the
  player's. The length stays the player's own figure, the one the loading script gives: Orca
  tells one track from another by title, artists and length, and a length that changed made
  it take the same track for another and for the listener skipping (seen on 2026-12-15). The
  page has no mute that can be read back, so Orca's mute is the volume at 0 with the level it
  had kept in the page's own storage (one number, under `orca.mute.level`). The player keeps
  its volume over a restart of its window, so the level has to last as long. A page found
  muted that way while Orca holds no mute is unmuted: a window closed while muted would
  otherwise come back silent.

## A hidden window

A browser holds back the sound of a page that is hidden and has never played. Orca's window
opens behind Orca (docs/evidence/e2e/open-behind.md), and a listener may minimize it before the
first track: the track then stayed "loading" until somebody looked at the window. So for a
player that is a web page, the connection that loads a track, presses play or seeks first asks
the browser to treat the page as one that is on show for as long as that connection lasts
(`Emulation.setFocusEmulationEnabled`). Nothing is read by it and nothing on screen changes.
This is asked of YouTube Music's page too, which is opened the same way.

## Signed out

Someone who is not signed in, or has no subscription, gets a preview of each track from Apple,
90 seconds long. Orca tells a preview by its length (30, 60 or 90 seconds against the track's)
and treats it as it treats a Spotify preview. The catalog answers either way.

## What Orca does not do

It does not read the listener's Apple account, token, library or cookies. It does not go
through the Windows mixer or by the name `msedge.exe`, which the listener's own Edge shares.
It uses no Apple developer token of its own: the page asks its own service, as it does for its
search field.

## Names and marks

"Apple Music" is a trademark of Apple Inc. Orca uses the name in text to say which service a
listener is on. The mark in the player list is drawn for Orca, two joined notes cut out of a
disc; it is not Apple's logo and uses none of it.

## Measured

docs/evidence/e2e/apple-music.md.
