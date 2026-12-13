// <wtl> project: orca | file: apps/desktop/src/strings/like.ts | author: watchthelight </wtl>
// The heart on the track that plays.
import type { LibraryFailure } from "../lib/library";
import type { Player } from "../lib/players";

const names: Record<Player, string> = { spotify: "Spotify", tidal: "TIDAL" };

export const like = {
  like: (title: string) => `Like ${title}`,
  unlike: (title: string) => `Remove ${title} from your liked songs`,
  notSignedIn: (player: Player) => `Sign in to ${names[player]} in Settings to like tracks.`,
  playerClosed: (player: Player) =>
    `Open ${names[player]} from Orca to like tracks. Orca likes them through the app.`,
  signInAgain: (player: Player) =>
    `Sign in to ${names[player]} again in Settings to let Orca change your liked songs.`,
  failure: (failure: LibraryFailure, player: Player) => {
    switch (failure.kind) {
      case "not_signed_in":
        return like.notSignedIn(player);
      case "player_closed":
        return like.playerClosed(player);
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
