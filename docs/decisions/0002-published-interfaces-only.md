<!-- <wtl> project: orca | file: docs/decisions/0002-published-interfaces-only.md | author: watchthelight </wtl> -->
# 0002: players are driven through published interfaces only

- Status: accepted, changed for a player Orca started with its debugging port: an exact track is
  loaded through the player's own page ([0007](0007-attach-to-the-players.md), 2026-12-12), its
  catalog is searched there ([0009](0009-the-players-own-catalogs.md), 2026-12-13), and play,
  pause, seek and volume are pressed there first
  ([0011](0011-the-players-own-controls.md), 2026-12-13)
- Date: 2026-12-11
- Gate: G0

## Context

There are two ways to make a desktop music player do something from outside.

One is the way Attune takes: restart Spotify and TIDAL with a remote debugging port, attach over the
Chrome DevTools Protocol and inject script that calls the clients' internal functions. It reaches
everything the client can do. It also modifies the clients at run time, depends on internals that
change with every client update, and sits squarely in what both providers' user terms forbid
(reverse engineering and modifying the client).

The other is to use what the providers and Windows publish for the purpose:

- the Windows system media controls (GSMTC), which both players implement;
- the link schemes both players register (`spotify:`, `tidal://`);
- the Core Audio session API for per-application volume;
- the providers' official web APIs for catalog data and, on Spotify, playback.

The directive rules out bypassing "DRM, authentication, subscription restrictions, advertisements,
certificate validation, or provider access controls" and asks for "permitted interfaces".

Live tests on 2026-12-11 showed the second way is enough: observe, play, pause, seek, next and
previous work on both players, Spotify loads an exact track, and TIDAL can be brought to an exact
track in about 1.3 s ([provider-capabilities.md](../research/provider-capabilities.md)).

## Decision

Orca uses only the four published routes above. It does not inject into, attach a debugger to,
patch or automate the user interface of either client. It calls no private or internal endpoint and
does not read the clients' files, caches, cookies or tokens.

## Consequences

- TIDAL track loading is the weak point: it takes a link plus `next` presses, it is slower than
  Spotify's, shuffle breaks it, and the adapter has to verify where it landed. The capability is
  reported as limited, never hidden.
- Neither player's own queue can be edited. The Pod queue lives in Orca, and Orca loads one track at
  a time.
- No ISRC or track id comes out of GSMTC. The track a listener starts by hand in the player has to
  be identified by catalog search on title, artist and duration, with a confidence score.
- Opening a link brings the player's window to the foreground. Orca has to hand focus back.
- A client update can still change what the link schemes do. The probes in `scripts/probes/` are the
  regression test for that.
- Published interfaces do not settle the terms question on their own. Both providers' developer
  terms have clauses about combining services
  ([provider-interfaces.md](../research/provider-interfaces.md)). That decision belongs to the owner
  and is tracked in PROJECT_STATE.md.
