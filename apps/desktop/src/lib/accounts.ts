// <wtl> project: orca | file: apps/desktop/src/lib/accounts.ts | author: watchthelight </wtl>
// How the sign-in to each music service stands, as the shell reports it, and what a failed
// sign-in comes back with.
import { isPlayer, type Player } from "./players";

export interface Account {
  player: Player;
  /** Reached through the player app with no sign-in (Spotify): `signedIn` then says the app is attached. */
  throughPlayer: boolean;
  /** Whether this build can sign in to the service at all. */
  available: boolean;
  signedIn: boolean;
  /** A sign-in was started and the browser has not come back yet. */
  waiting: boolean;
}

export type SignInFailure =
  | { kind: "unavailable" | "busy" | "cancelled" }
  | { kind: "failed"; detail: string };

/** What the settings screen asks about sign-in. The app hands it the shell's commands. */
export interface AccountDesk {
  list(): Promise<Account[]>;
  /** Rejects with a `SignInFailure`. */
  signIn(player: Player): Promise<void>;
  cancel(): Promise<void>;
  signOut(player: Player): Promise<void>;
}

export function parseAccounts(value: unknown): Account[] | null {
  if (!Array.isArray(value)) return null;
  const list: Account[] = [];
  for (const item of value as unknown[]) {
    if (typeof item !== "object" || item === null) return null;
    const { player, available, signed_in, waiting, through_player } = item as Record<string, unknown>;
    if (!isPlayer(player)) return null;
    if (typeof available !== "boolean" || typeof signed_in !== "boolean") return null;
    if (typeof waiting !== "boolean") return null;
    list.push({ player, available, signedIn: signed_in, waiting, throughPlayer: through_player === true });
  }
  return list;
}

/** Reads what a rejected sign-in carries. Anything else is a failure with its text. */
export function signInFailure(error: unknown): SignInFailure {
  if (typeof error === "object" && error !== null) {
    const { kind, detail } = error as Record<string, unknown>;
    if (kind === "unavailable" || kind === "busy" || kind === "cancelled") return { kind };
    if (kind === "failed" && typeof detail === "string") return { kind, detail };
  }
  return { kind: "failed", detail: error instanceof Error ? error.message : String(error) };
}
