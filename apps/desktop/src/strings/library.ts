// <wtl> project: orca | file: apps/desktop/src/strings/library.ts | author: watchthelight </wtl>
// Search and the listener's own library in the Add tracks panel.
import type { LibraryFailure } from "../lib/library";

const names: Record<string, string> = {
  spotify: "Spotify",
  tidal: "TIDAL",
  youtube_music: "YouTube Music",
  qobuz: "Qobuz",
  apple_music: "Apple Music",
  soundcloud: "SoundCloud",
};

export const library = {
  search: "Search",
  yours: "Your library",
  liked: "Liked Songs",
  playlists: "Playlists",
  albums: "Albums",
  artists: "Artists",
  tracks: "Tracks",
  popular: "Popular",
  more: "Show more",
  loading: "Loading",
  empty: "Nothing here yet.",
  back: "Back",
  addAll: "Add all",
  addingAll: "Adding",
  addedAll: (count: number) => `${count} ${count === 1 ? "track" : "tracks"} added`,
  /** `why` is the Pod's reason for stopping, as the Pod gave it, or null when it gave none. */
  addAllPartly: (added: number, all: number, why: string | null) =>
    `${added} of ${all} tracks added.${why === null ? "" : ` ${why}`}`,
  count: (count: number) => `${count} ${count === 1 ? "track" : "tracks"}`,
  by: (who: string) => `By ${who}`,
  album: "Album",
  playlist: "Playlist",
  artist: "Artist",
  toPlaylist: "Add to playlist",
  toPlaylistNamed: (title: string) => `Add ${title} to a playlist`,
  addedTo: (playlist: string) => `Added to ${playlist}`,
  noPlaylists: "You have no playlists Orca can add to.",
  like: (title: string) => `Like ${title}`,
  unlike: (title: string) => `Remove ${title} from your liked songs`,
  libraryOff: (service: string) => `Your ${service} library shows here when Orca can reach it.`,
  failure: (failure: LibraryFailure, provider: string): string => {
    const service = names[provider] ?? provider;
    switch (failure.kind) {
      case "not_signed_in":
        return `Sign in to ${service} in Settings to see your library.`;
      case "player_closed":
        return `Open ${service} from Orca to see your library.`;
      case "sign_in_again":
        return `Sign in to ${service} again in Settings to see your library.`;
      case "refused":
        return `${service} refused the request.`;
      case "missing":
        return `${service} no longer has that.`;
      case "failed":
        return `${service} didn't answer (${failure.detail}).`;
    }
  },
};
