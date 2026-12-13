// <wtl> project: orca | file: apps/desktop/src/strings/like.ts | author: watchthelight </wtl>
// The heart on the track that plays.
import type { LibraryFailure } from "../lib/library";
import type { Player } from "../lib/players";

const names: Record<Player, string> = { spotify: "Spotify", tidal: "TIDAL" };

export const like = {
  like: (title: string) => `Like ${title}`,
  unlike: (title: string) => `Remove ${title} from your liked songs`,
  notSignedIn: (player: Player) => `Sign in to ${names[player]} in Settings to like tracks.`,
  // TIDAL lets Orca ask for the liked-songs permission only once it is enabled for Orca's app,
  // so a new sign-in does not help there yet.
  signInAgain: (player: Player) =>
    player === "tidal"
      ? "Orca cannot change your TIDAL liked songs yet."
      : `Sign in to ${names[player]} again in Settings to let Orca change your liked songs.`,
  failure: (failure: LibraryFailure, player: Player) => {
    switch (failure.kind) {
      case "not_signed_in":
        return like.notSignedIn(player);
      case "sign_in_again":
        return like.signInAgain(player);
      case "refused":
        return `${names[player]} turned the change down.`;
      case "missing":
        return `${names[player]} does not know this track.`;
      case "failed":
        return `The like did not go through (${failure.detail}).`;
    }
  },
};
