// <wtl> project: orca | file: apps/desktop/src/strings/players.ts | author: watchthelight </wtl>
// The music player choice: the players' names and what is known about each.
import type { Player, Presence } from "../lib/players";

const names: Record<Player, string> = {
  spotify: "Spotify",
  tidal: "TIDAL",
  youtube_music: "YouTube Music",
  qobuz: "Qobuz",
  apple_music: "Apple Music",
  soundcloud: "SoundCloud",
};

const presence: Record<Presence, string> = {
  connected: "Connected",
  running: "Not visible to Orca",
  not_running: "Not running",
};

export const players = {
  label: "Music player",
  names,
  presence,
  open: (name: string): string => `Open ${name}`,
  restart: (name: string): string => `Restart ${name}`,
  /** The same two on the player's own row, where its name stands beside them. */
  openShort: "Open",
  restartShort: "Restart",
  /** Under the restart button. The player was started outside Orca. */
  restartWhy: (name: string): string =>
    `${name} wasn't started by Orca, so tracks load through a link. Restart ${name} to load them directly. This stops what it's playing.`,
  notRestarted: (name: string, reason: string): string =>
    `Couldn't restart ${name} (${reason}).`,
  /** Tooltip for "Not visible to Orca". */
  noSession: (name: string): string =>
    `${name} is running, but Windows doesn't show it as a music player yet. Play something in ${name} once, then try again.`,
  unreadable: (reason: string): string => `Couldn't check the players (${reason}).`,
  notOpened: (name: string, reason: string): string => `Couldn't open ${name} (${reason}).`,
} as const;
