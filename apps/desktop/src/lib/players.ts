// <wtl> project: orca | file: apps/desktop/src/lib/players.ts | author: watchthelight </wtl>
// The music players and what the shell's `player_status` command reports about them.

export type Player = "spotify" | "tidal" | "youtube_music" | "qobuz" | "apple_music" | "soundcloud";

/**
 * How far a player is within reach: its program is not running, it runs but Windows lists no
 * media session for it, or Windows lists one.
 */
export type Presence = "not_running" | "running" | "connected";

export interface PlayerStatus {
  player: Player;
  presence: Presence;
  /**
   * The player runs with its debugging port, so Orca can ask its page for an exact track.
   * False for a player that was started outside Orca.
   */
  direct?: boolean;
}

export const players: readonly Player[] = ["spotify", "tidal", "youtube_music", "qobuz", "apple_music", "soundcloud"];
const presences: readonly Presence[] = ["not_running", "running", "connected"];

export function isPlayer(value: unknown): value is Player {
  return players.includes(value as Player);
}

export function parseStatuses(value: unknown): PlayerStatus[] | null {
  if (!Array.isArray(value)) return null;
  const list: PlayerStatus[] = [];
  for (const item of value as unknown[]) {
    if (typeof item !== "object" || item === null) return null;
    const { player, presence, direct } = item as Record<string, unknown>;
    if (!isPlayer(player) || !presences.includes(presence as Presence)) return null;
    list.push({ player, presence: presence as Presence, direct: direct === true });
  }
  return list;
}

export function presenceOf(
  statuses: readonly PlayerStatus[] | null,
  player: Player,
): Presence | null {
  return statuses?.find((status) => status.player === player)?.presence ?? null;
}

/** A player that runs, but was started without the port Orca loads exact tracks through. */
export function needsRestart(statuses: readonly PlayerStatus[] | null, player: Player): boolean {
  const status = statuses?.find((entry) => entry.player === player);
  return status !== undefined && status.presence !== "not_running" && status.direct === false;
}

/**
 * The player in use. A choice the person made stands. Without one it is the first player that
 * is connected, then the first that is running, then the first on the list.
 */
export function choose(statuses: readonly PlayerStatus[] | null, picked: Player | null): Player {
  if (picked !== null) return picked;
  for (const wanted of ["connected", "running"] as const) {
    const found = statuses?.find((status) => status.presence === wanted);
    if (found !== undefined) return found.player;
  }
  return "spotify";
}
