// <wtl> project: orca | file: apps/desktop/src/lib/shell.ts | author: watchthelight </wtl>
// Every command the main window asks of the shell. The window is granted exactly these in
// src-tauri/capabilities/main.json, and tests/shell_config.rs reads this file to hold the two
// together.
import { invoke } from "@tauri-apps/api/core";
import { settings as words } from "../strings/settings";
import { parseAppInfo, type AppInfo } from "./info";
import { parseStatuses, type Player, type PlayerStatus } from "./players";

/** What went wrong, as one line. The shell's commands fail with a plain string. */
export function reason(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** The interface has built its screen. This is the last startup stage the shell waits for. */
export function interfaceReady(): Promise<void> {
  return invoke("interface_ready");
}

export async function appInfo(): Promise<AppInfo> {
  const info = parseAppInfo(await invoke<unknown>("app_info"));
  if (info === null) throw new Error(words.badFacts);
  return info;
}

export async function playerStatus(): Promise<PlayerStatus[]> {
  const statuses = parseStatuses(await invoke<unknown>("player_status"));
  if (statuses === null) throw new Error(words.badFacts);
  return statuses;
}

export function openPlayer(player: Player): Promise<void> {
  return invoke("open_player", { player });
}
