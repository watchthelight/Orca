<!-- <wtl> project: orca | file: docs/decisions/0009-the-players-own-catalogs.md | author: watchthelight </wtl> -->
# 0009: Orca asks the players' own catalogs

- Status: accepted
- Date: 2026-12-13
- Gate: G2
- Extends: [0007](0007-attach-to-the-players.md)

## Context

Until now a listener could search and add tracks only after a sign-in in Orca's settings, or with
development credentials. The sign-in goes through developer apps of Spotify and TIDAL that Orca's
owner registered. Spotify lets such an app serve five named accounts, so a friend who installs
Orca cannot search before the owner has added that friend by hand. In the first Pod between two
computers on 2026-12-13 the guest had no sign-in, and the test named the guest's tracks for it
([two-machines.md](../evidence/e2e/two-machines.md)).

Both players have a search of their own and know their whole catalog. Decision 0007 already lets
Orca run script in a player's page, through the debugging port on the loopback address, to load a
track. The owner asked on 2026-12-12 for more of the same: "attach it to tidal and spotify so it
uses their searches, their catalogues, their everything."

## Decision

Orca asks the player's own page for tracks: a text search, and one track by its id. For each
service that catalog is asked first. The service's web API on the listener's sign-in, or on
development credentials, stands behind it and answers when the player does not run with its port.

What the two scripts do, `crates/players/src/attach/tidal-catalog.js` and `spotify-catalog.js`:

- TIDAL: they hand the app's own store the action its search field hands it, and read the result
  list and the track entries from the store. One track by id uses the action the app's track page
  uses.
- Spotify: they call the function the app's search page and track page call. The app names each
  of its questions by a code that changes with its version, and the script reads that code from
  the app's own script files, the ones the page already runs.
- Each row that comes back holds the id, title, version, artists, album, album id, length, ISRC
  (TIDAL only), the explicit mark, the year and the cover's name or address. Nothing else is read.

The limits of it, which are the limits of 0007 with one thing made plain:

- Orca reads no cookie, token or account detail and sends no request to a service's private
  address itself. The player sends the request, the way it does when the listener types in its
  search field, with the session it already has. Orca causes that request and reads the answer.
  That is more than 0007 allowed, and it is what the owner asked for.
- Nothing shows in the player: the search field, the list of recent searches and the page on show
  stay as they were (measured on TIDAL 2.48.0; Spotify's call has no view of its own).
- A row is provider data like any other. `crates/catalog/src/page.rs` checks the id against the
  service's id form, cleans every text, takes a cover only from the service's image host, and
  drops a row that does not make a valid track.
- No audio is read, and DRM, sign-in, subscription and advertisements are left alone. A track the
  player marks as not playable for this account is left out.
- A player without the port is not asked. Search then needs the sign-in as before, and the
  interface says which of the two is missing.

Playing, pausing, seeking, volume and watching the player stay on the Windows media controls and
the audio session, as decided in 0002. They work there and they are measured. Moving them to the
page is not part of this decision. (Decision [0011](0011-the-players-own-controls.md) moved play,
pause, seek and volume on the owner's word later the same day. Watching stays as it was.)

## Consequences

- A listener whose player Orca started can search, add tracks and have the other side's tracks
  found with no sign-in in Orca and no developer app in between. Measured on 2026-12-13 with
  TIDAL 2.48.0 and Spotify 1.3.13 and no sign-in: a TIDAL search hit was found on Spotify by its
  ISRC in 681 ms, and a Spotify search hit was found on TIDAL by title, artist and length in
  187 ms (`live_players_catalogs` in `apps/desktop/src-tauri/src/pod.rs`).
- Spotify's page gives no ISRC with a track. A track added from Spotify is matched on the other
  side by title, artists and length, which is a weaker proof than a shared code. A track added
  from TIDAL carries its code, and Spotify's search finds a code exactly.
- The scripts depend on more of the two pages than before: the names of TIDAL's search actions
  and lists, and Spotify's catalog function and the form of its script files. A client update can
  break them without notice. Search then falls back to the sign-in, or says that it cannot run.
- Spotify's script was run on one install, which carries a third-party theme tool that changes
  the app's script files. On an untouched install the code is looked for in the same way, and
  that has not been run.
- The terms question of 0007 grows with it: Orca now makes the player ask its service on Orca's
  behalf. It stays with the owner (issue #1).
