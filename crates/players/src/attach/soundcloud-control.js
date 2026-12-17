// <wtl> project: orca | file: crates/players/src/attach/soundcloud-control.js | author: watchthelight </wtl>
//
// Placeholder. The real player attach layer is closed source and is not part of the public
// repository (see CONTRIBUTING.md, "Closed parts", and docs/LICENSING.md). The release build
// replaces this file with the real script from the private Orca-attach repository and obfuscates
// it before embedding it in the signed Orca.exe.
//
// This placeholder is valid and safe: it refuses every request cleanly, so a build made from the
// public source alone runs, but cannot drive Spotify, TIDAL, YouTube Music, Qobuz, Apple Music or
// SoundCloud.
// The simulated player (ORCA_DEV_PLAYER=sim) does not use this layer and works fully.
async (..._args) => {
  return { ok: false, why: "the player attach layer is closed source and is not part of this build" };
}
