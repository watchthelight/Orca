<!-- <wtl> project: orca | file: docs/decisions/0015-spotify-through-its-own-app.md | author: watchthelight </wtl> -->
# 0015: Spotify through its own app, without the Web API

Status: accepted on 2026-12-13 and carried out the same day. On the owner's word of that day,
choosing "Like through Spotify's page" for the heart, and then:

> "You should rework Orca to attach to spotify and thus not require anybody's emails to be added
> to our web dashboard."

## Why

Orca's Spotify app is in development mode. Spotify's Web API then answers only accounts whose
email the owner added to the app's dashboard, at most 25 of them. Every Spotify listener outside
that list could not sign in, so the heart, the library and the profile picture did not work for
them. The Spotify desktop app already answers for its listener: Orca starts it with a debugging
port on the loopback address (decision 0007) and asks its page for tracks (0009) and presses its
controls (0011). Asking the same app for the listener's library needs no dashboard at all.

## What Orca does through the app

The script `crates/players/src/attach/spotify-library.js` runs in the app's page and calls the
services the app's own pages and buttons use:

| Orca asks for | The app's service |
|---|---|
| whether tracks are liked; a like, or taking it back | `LibraryAPI.contains`, `add`, `remove` (the app's heart) |
| the listener's playlists, folders opened | `RootlistAPI.getContents` (the sidebar) |
| saved albums | `LibraryAPI.getContents` with the Albums filter (`"0"`) |
| Liked Songs | `LibraryAPI.getTracks` |
| a playlist's tracks | `PlaylistAPI.getContents` |
| an album's tracks | the app's `getAlbum` question |
| search for tracks, albums, artists | the app's `searchDesktop` question |
| an artist's page | the app's `queryArtistOverview` question |
| adding tracks to a playlist | `PlaylistAPI.add`, at the end (the app's Add to playlist) |
| the listener's name and picture | `UserAPI.getUser` |

The questions are named by codes read from the app's own script files, as the catalog script
does (decision 0009). The shell wraps the script in `PageLibrary` (`crates/catalog`), which checks
every row as it checks a Web API answer: ids of 22 letters and digits, text cleaned, covers only
from `i.scdn.co`, a place in a list only an offset. The app rounds track lengths to whole seconds
in its library answers; a track put into a Pod is looked up again by id, which gives the exact
length.

Spotify's sign-in is gone from Orca: Settings showed Spotify as "Through the Spotify app" until
1.8.1 and, since 1.8.2, lists a service under Sign-in only if it has a sign-in, so Spotify has
no row there (its state and its Open button are under Music player). A
Spotify sign-in kept by an earlier version is deleted from the Windows Credential Manager when
Orca starts. Search and the Pod's track lookup already went through the app (decision 0009).

Checked live on 2026-12-13, Spotify 1.3.13, with sign-ins off in the test copy: every request
above answered. The like was done through the heart and read back. On the owner's word, one track
("Blind Spots" by C418) was added to his playlist "masterpieces" through `library_add`: 49
tracks before, 50 after, the new one last.

## Limits

- The same as decisions 0007, 0009 and 0011: the port is on the loopback address, Orca opens it
  only when it starts the player, and a player without it is not asked. No cookie, token or
  account detail is read. The script returns only whether it worked, a reason when it did not,
  and what was asked for: whether tracks are liked, rows of tracks, albums, playlists and
  artists, and the listener's display name and picture.
- A change to the listener's library happens only on their press: a like, taking it back, or
  adding tracks to one of their playlists. Nothing is changed on its own.
- Ids are checked before they reach the script (22 letters and digits): at most 50 tracks a
  read, one for a like, 50 for adding to a playlist.
- The services are internals of the app, read on Spotify 1.3.13. Every step checks what it
  relies on and gives up with a reason; the heart then stays disabled and says why.

## What it changes

- Spotify needs no sign-in in Orca anywhere: the heart, the library screens and the profile
  picture need Spotify started from Orca, and say so when it was not.
- TIDAL is not affected: its library stays on its Web API, which has no such list of accounts.
