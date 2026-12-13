// <wtl> project: orca | file: apps/desktop/src/strings/players.ts | author: watchthelight </wtl>
// The music player choice: the players' names and what is known about each.
import type { Player, Presence } from "../lib/players";

const names: Record<Player, string> = { spotify: "Spotify", tidal: "TIDAL" };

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
  /** Under the restart button. The player was started outside Orca. */
  restartWhy: (name: string): string =>
    `${name} was not started by Orca, so tracks load through a link. Restart ${name} to load them directly. This stops what it is playing.`,
  notRestarted: (name: string, reason: string): string =>
    `${name} could not be restarted (${reason}).`,
  /** Tooltip for "Not visible to Orca". */
  noSession: (name: string): string =>
    `${name} is running, but Windows does not show it as a music player yet. Play something in ${name} once, then try again.`,
  unreadable: (reason: string): string => `The players could not be checked (${reason}).`,
  notOpened: (name: string, reason: string): string => `${name} could not be opened (${reason}).`,
} as const;
