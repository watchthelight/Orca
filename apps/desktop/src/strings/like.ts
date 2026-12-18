// <wtl> project: orca | file: apps/desktop/src/strings/like.ts | author: watchthelight </wtl>
// The heart on the track that plays.
import type { LibraryFailure } from "../lib/library";
import type { Player } from "../lib/players";

const names: Record<Player, string> = {
  spotify: "Spotify",
  tidal: "TIDAL",
  youtube_music: "YouTube Music",
  qobuz: "Qobuz",
  apple_music: "Apple Music",
  soundcloud: "SoundCloud",
};

export const like = {
  like: (title: string) => `Like ${title}`,
  unlike: (title: string) => `Remove ${title} from your liked songs`,
  notSignedIn: (player: Player) => `Sign in to ${names[player]} in Settings to like tracks.`,
  playerClosed: (player: Player) =>
    `Open ${names[player]} from Orca to like tracks.`,
  signInAgain: (player: Player) =>
    `Sign in to ${names[player]} again in Settings to like tracks.`,
  failure: (failure: LibraryFailure, player: Player) => {
    switch (failure.kind) {
      case "not_signed_in":
        return like.notSignedIn(player);
      case "player_closed":
        return like.playerClosed(player);
      case "sign_in_again":
        return like.signInAgain(player);
      case "refused":
        return `${names[player]} refused the change.`;
      case "missing":
        return `${names[player]} doesn't know this track.`;
      case "failed":
        return `The change didn't go through (${failure.detail}).`;
    }
  },
};
