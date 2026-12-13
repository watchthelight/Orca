<!-- <wtl> project: orca | file: docs/decisions/0007-attach-to-the-players.md | author: watchthelight </wtl> -->
# 0007: Orca asks the players' own pages for an exact track

- Status: accepted, extended by [0009](0009-the-players-own-catalogs.md) (catalog) and
  [0011](0011-the-players-own-controls.md) (play, pause, seek and volume) on 2026-12-13
- Date: 2026-12-12
- Gate: G2
- Changes: [0002](0002-published-interfaces-only.md), which ruled this out

## Context

Decision 0002 kept Orca to the Windows media controls, the players' link schemes, the Core Audio
session API and the official web APIs. On TIDAL that left one way to load a track: open the link
of the track, which starts the track's album from its first item, and press `next` until the track
is reached. The owner's first Pod on TIDAL on 2026-12-12 showed what that is like for a listener:
"it does is skip through the entire album in tidal until it gets to dog, which is super weird and
doesn't work for me". Track 19 of an album is 19 presses, each one a track that starts and is cut
off.

No published route does better. TIDAL's catalog lists one link per track, the sharing link, and
its desktop program starts the album for it. The official API can build a playlist of one track,
but only a public or an unlisted one, in the listener's account.

Both desktop players are browser applications. Started with `--remote-debugging-port`, each lets a
program on the same machine run script in its page. The owner was told what that costs (it depends
on internals that change with client updates, and both providers' user terms speak against
modifying the client) and decided on 2026-12-12: "You can change orca's rule in order to create a
better app. Attach to the client, for both Spotify AND TIDAL."

## Decision

Orca starts Spotify and TIDAL with a debugging port on the loopback address (TIDAL 43121, Spotify
43122) and asks the player's own page to load one track, paused. Everything else stays on the
routes of decision 0002: observing, play, pause, seek, next, previous and volume go through the
Windows media controls and the Core Audio session API.

The limits of it:

- The port is used for one thing, loading a track. The scripts are two files of the repository,
  `crates/players/src/attach/tidal.js` and `spotify.js`, and they return whether it worked, and
  from TIDAL the title and the length. Orca reads no cookie, token, account detail or page content
  through the port.
- No audio is read, DRM, sign-in, subscription and advertisements are left alone. An advertisement
  that plays in Spotify is not skipped: the script refuses and says so.
- A player that runs without the port is driven as before, through its link. Orca does not close a
  running player by itself. The music player choice shows "Restart Spotify" or "Restart TIDAL" with
  the reason, and the listener decides.
- A load through the page that fails for any reason falls back to the link. The adapter still
  checks title, artists and length of what the player then holds, as it did before.
- Nothing of Attune's code is used ([0001](0001-no-attune-code.md)). What was taken from its notes
  is that the route exists.

## Consequences

- A track loads in under a second on both players, with nothing audible on the way
  ([provider-capabilities.md](../research/provider-capabilities.md) has the measurements).
- A debugging port on the loopback address is open for as long as a player runs that Orca started.
  Any program of the same user on the same machine can connect to it and do what the player's page
  can do, which includes reading the page. The threat model says what that means
  ([threat-model.md](../architecture/threat-model.md)).
- The scripts depend on how the two pages are built: where the page keeps its store (TIDAL) and
  its player object (Spotify). A client update can break them without notice. The fallback to the
  link keeps a Pod working then, with the album walk on TIDAL.
- A Spotify from the Microsoft Store cannot be given the argument. It is started through its link
  and loads through its link. Not tested: no such install was at hand.
- The terms question is sharper than under 0002. Both providers' user terms speak against
  modifying or reverse engineering the client. The decision belongs to the owner, who took it, and
  it is tracked with the other terms questions in PROJECT_STATE.md (issue #1).
