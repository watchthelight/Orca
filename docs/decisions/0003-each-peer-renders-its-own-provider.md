<!-- <wtl> project: orca | file: docs/decisions/0003-each-peer-renders-its-own-provider.md | author: watchthelight </wtl> -->
# 0003: each peer shows its own provider's content; only identity and timing cross the wire

- Status: accepted
- Date: 2026-12-11
- Gate: G0

## Context

In a Pod one person may be on Spotify and the other on TIDAL. Something has to tell the guest which
recording the host is playing. The providers' developer terms restrict moving their content and data
into another service, altering artwork, and caching
([provider-interfaces.md](../research/provider-interfaces.md)). The directive also says that no audio
passes through Orca and that remote metadata and artwork URLs are untrusted input.

## Decision

What one Orca instance sends to the other about a track is limited to:

- the ISRC, which is an industry identifier assigned by the rights holder and not owned by either
  provider;
- plain text needed to find and confirm the recording when the ISRC is missing or ambiguous: title,
  artist names, album title, version text, duration, explicit flag;
- the provider-specific id as an opaque string, so that two peers on the same provider skip the
  lookup;
- timing and session state.

Each instance then resolves the track in its own provider's catalog, with its own account, and shows
the artwork, title and artist that its own provider returns. Artwork bytes and artwork URLs are
never sent between peers. Audio is never touched.

## Consequences

- The two listeners can see slightly different artwork or title spelling for the same recording.
  That is correct: each sees what the service they pay for shows.
- The background environment (blur, palette) is computed locally from the local provider's artwork.
  Whether TIDAL's terms allow that processing is listed for the owner's decision.
- A guest whose catalog lacks the recording gets an explicit unavailable state for that queue item.
  Orca never substitutes a different recording silently.
- No image proxying, no shared artwork cache, no metadata database.
- Peer messages carry short bounded strings only, which keeps the untrusted-input surface small.
- The terms exposure is reduced, not removed: an ISRC read from one provider's API is still used to
  query the other's. The owner decides whether that is acceptable.
