// <wtl> project: orca | file: apps/desktop/src/lib/library.ts | author: watchthelight </wtl>
// The listener's own library at their service, as the shell reports it
// (`apps/desktop/src-tauri/src/library.rs`): playlists, liked songs, saved albums, albums and
// artists in search. Everything here goes through the service's web API on the listener's own
// sign-in.
import type { Hit } from "./pod";

export type ShelfKind = "playlist" | "album" | "liked";

/** A list of tracks the listener can open. */
export interface Shelf {
  kind: ShelfKind;
  /** The service's id. Empty for the liked songs. */
  id: string;
  name: string;
  by: string | null;
  count: number | null;
  artwork: string | null;
  /** Whether tracks can be added to it. */
  editable: boolean;
}

export interface ArtistRef {
  id: string;
  name: string;
  artwork: string | null;
}

export interface LibraryState {
  signed_in: boolean;
  /** The kept sign-in lacks the library permissions: a new sign-in grants them. */
  sign_in_again: boolean;
  /** The library goes through the player app (Spotify): `signed_in` then says it is reachable. */
  through_player: boolean;
}

export interface Paged<T> {
  items: T[];
  next: string | null;
}

export interface Found {
  tracks: Hit[];
  albums: Shelf[];
  artists: ArtistRef[];
}

export interface Artist {
  artist: ArtistRef;
  top: Hit[];
  albums: Shelf[];
}

export type LibraryFailure =
  | { kind: "not_signed_in" }
  | { kind: "player_closed" }
  | { kind: "sign_in_again" }
  | { kind: "refused" }
  | { kind: "missing" }
  | { kind: "failed"; detail: string };

export function isLibraryFailure(value: unknown): value is LibraryFailure {
  return typeof value === "object" && value !== null && typeof (value as LibraryFailure).kind === "string";
}