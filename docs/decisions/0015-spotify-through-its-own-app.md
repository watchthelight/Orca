<!-- <wtl> project: orca | file: docs/decisions/0015-spotify-through-its-own-app.md | author: watchthelight </wtl> -->
# 0015: Spotify through its own app, without the Web API

Status: accepted on 2026-12-13, being carried out. On the owner's word of that day, choosing
"Like through Spotify's page" for the heart, and then:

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
app's own library service, `LibraryAPI`, the one the app's heart button calls:

- `contains(...uris)` reads whether tracks are in Liked Songs;
- `add({ uris })` and `remove({ uris })` like one track or take the like back, only on the
  listener's press in Orca, and the change is read back before Orca says it worked.

The rest of the library (playlists, saved albums, the tracks of each, artist pages, adding to a
playlist) and the profile picture are to go the same way, each through the service the app's
own page uses for it, and this record is extended as each one is measured. Until a part is
moved, it stays on the Web API for a listener who signed in.

## Limits

- The same as decisions 0007, 0009 and 0011: the port is on the loopback address, Orca opens it
  only when it starts the player, and a player without it is not asked. No cookie, token or
  account detail is read. The script returns only whether it worked, a reason when it did not,
  and for each track asked about whether it is liked.
- A change to the listener's library happens only on their press: a like, taking it back, or
  (later) adding to a playlist. Nothing is changed on its own.
- Track ids are checked before they reach the script (22 letters and digits); at most 50 a call,
  one for a change.
- The services are internals of the app, read on Spotify 1.3.13. Every step checks what it
  relies on and gives up with a reason; the heart then stays disabled and says why.

## What it changes

- The heart on Spotify needs no sign-in in Orca: it needs Spotify started from Orca. Its
  disabled text says so when the app was not.
- TIDAL is not affected: its library stays on its Web API, which has no such list of accounts.
