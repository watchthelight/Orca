// <wtl> project: orca | file: apps/desktop/src/lib/shell.ts | author: watchthelight </wtl>
// Every command the main window asks of the shell. The window is granted exactly these in
// src-tauri/capabilities/main.json, and tests/shell_config.rs reads this file to hold the two
// together.
import { invoke } from "@tauri-apps/api/core";
import { settings as words } from "../strings/settings";
import { parseAccounts, type Account } from "./accounts";
import { parseAppInfo, type AppInfo } from "./info";
import { parseStatuses, type Player, type PlayerStatus } from "./players";
import type { Artist, Found, LibraryState, Paged, Shelf, ShelfKind } from "./library";
import type {
  Asked,
  FriendCode,
  FriendStats,
  FriendsPage,
  FriendsState,
  FriendsSummary,
  ListedPod,
} from "./friends";
import type { Command, Hit, Linked, PodView, Presets, Reach, Telemetry } from "./pod";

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

/** Closes the player and starts it again so that Orca can load exact tracks in it. */
export function restartPlayer(player: Player): Promise<void> {
  return invoke("restart_player", { player });
}

/** Who the listener is in a Pod: the player they use, and how the other side sees them. */
export interface Identity {
  player: Player;
  name: string;
  hue: number;
}

/** Creates a Pod with this window as its host. Fails with a `StartFailure`. */
export function podCreate(who: Identity): Promise<void> {
  return invoke("pod_create", { ...who });
}

/** Joins the Pod a code or an invitation link names. Fails with a `StartFailure`. */
export function podJoin(who: Identity, invitation: string): Promise<void> {
  return invoke("pod_join", { ...who, invitation });
}

/** Asks the Pod for something. Fails with a `Refusal` that says why not. */
export function podCommand(command: Command): Promise<void> {
  return invoke("pod_command", { command });
}

/** What Web Control is serving now, if the host has turned it on. */
export interface WebControlOpened {
  url: string;
  token: string;
}

/** How Web Control is reached: on the home network, or through the relay from any network. */
export type WebControlMode = "local" | "relay";

/** Turns Web Control on in the given mode and returns the address and token for the QR code. */
export function webControlStart(mode: WebControlMode): Promise<WebControlOpened> {
  return invoke<WebControlOpened>("webcontrol_start", { mode });
}

/** Turns Web Control off. */
export function webControlStop(): Promise<void> {
  return invoke("webcontrol_stop");
}

/** What Web Control is serving now, or null when it is off. */
export function webControlOpened(): Promise<WebControlOpened | null> {
  return invoke<WebControlOpened | null>("webcontrol_opened");
}

/** The computer's latitude and longitude from the Windows location service, for the live sky.
 * Rejects with a reason to show when location is off or not allowed. Kept on this computer. */
export function skyLocate(): Promise<[number, number]> {
  return invoke<[number, number]>("sky_locate");
}

/** The Pod as it stands, or null when this window is in none. Changes arrive as events. */
export function podView(): Promise<PodView | null> {
  return invoke<PodView | null>("pod_view");
}

export function podTelemetry(): Promise<Telemetry | null> {
  return invoke<Telemetry | null>("pod_telemetry");
}

export function podReach(): Promise<Reach | null> {
  return invoke<Reach | null>("pod_reach");
}

/** Leaves or ends the Pod and frees the window for another. */
export function podClose(): Promise<void> {
  return invoke("pod_close");
}

/** Tracks for a search text. Fails with a `FindFailure`. */
export function trackSearch(query: string): Promise<Hit[]> {
  return invoke<Hit[]>("track_search", { query });
}

/** What a pasted track link names. Fails with a `FindFailure`. */
export function trackLink(text: string): Promise<Linked> {
  return invoke<Linked>("track_link", { text });
}

/** The bytes of a cover from a music service's image host. */
export function cover(address: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("cover", { address });
}

/** The bytes of the cover the player shows with `title`. Empty when it shows none. */
export function playerCover(player: Player, title: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("player_cover", { player, title });
}

/** The bytes of the night sky's finer map for a window that needs `level`, once the shell has
 * the maps on disk (crates/app/src/skymap.rs, started at launch). Empty when none is needed or
 * held. */
export function skyMap(level: number): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("sky_map", { level });
}

/** Leaves or ends the Pod, then quits Orca. */
export function quitOrca(): Promise<void> {
  return invoke("quit_orca");
}

/**
 * The invitation link that was opened outside Orca, or null. The shell hands a link out once
 * and has checked only that it is written as one.
 */
export function takeInvitation(): Promise<string | null> {
  return invoke<string | null>("take_invitation");
}

/**
 * Removes the track matches Orca keeps on this computer. Resolves with how many files that
 * was, and fails with `in_pod` during a Pod.
 */
export function clearMatches(): Promise<number> {
  return invoke<number>("clear_matches");
}

/** The installed version is independent of the running executable's version. */
export interface InstallationState {
  version: string | null;
}

/** Development builds have no installation controls. */
export function installationState(): Promise<InstallationState | null> {
  return invoke<InstallationState | null>("installation_state");
}

export function installOrca(): Promise<void> {
  return invoke("install_orca");
}

export function uninstallOrca(): Promise<void> {
  return invoke("uninstall_orca");
}

/** Null for copies without a per-user installation. */
export function desktopShortcut(enabled: boolean | null = null): Promise<boolean | null> {
  return invoke<boolean | null>("desktop_shortcut", { enabled });
}

/** What a look at the release page found. */
export interface UpdateState {
  current: string;
  /** A newer version that is published, or null. */
  latest: string | null;
  /** Whether this copy can replace itself. A development build cannot. */
  installable: boolean;
}

/** Asks the release page for a newer version. Nothing asks it but this. */
export async function updateCheck(installed = false): Promise<UpdateState> {
  const found = await invoke<unknown>("update_check", { installed });
  if (typeof found !== "object" || found === null) throw new Error(words.badFacts);
  const { current, latest, installable } = found as Record<string, unknown>;
  if (typeof current !== "string" || (latest !== null && typeof latest !== "string")) {
    throw new Error(words.badFacts);
  }
  return { current, latest, installable: installable === true };
}

/**
 * Downloads the version the last check found, checks its signature, puts it in place and
 * starts Orca again. During a Pod it fails with `in_pod` unless `endPod` says the person agreed to
 * end the Pod for it.
 */
export function updateInstall(endPod = false, installed = false): Promise<void> {
  return invoke("update_install", { endPod, installed });
}

/** The license texts that came with this copy. Rejects with "missing" when none did. */
export function licenseNotices(): Promise<string> {
  return invoke<string>("license_notices");
}

/** How the sign-in to each music service stands. */
export async function accounts(): Promise<Account[]> {
  const list = parseAccounts(await invoke<unknown>("accounts"));
  if (list === null) throw new Error(words.badFacts);
  return list;
}

/**
 * Opens the service's sign-in page in the browser and resolves when the browser has come
 * back. Rejects with what `signInFailure` reads.
 */
export function accountSignIn(player: Player): Promise<void> {
  return invoke("account_sign_in", { player });
}

export function accountCancel(): Promise<void> {
  return invoke("account_cancel");
}

export function accountSignOut(player: Player): Promise<void> {
  return invoke("account_sign_out", { player });
}

/**
 * The original profile picture of the signed-in account at a service. Rejects with a plain
 * string: "not_signed_in", "sign_in_again", "no_picture" or "network: <why>".
 */
export function accountPicture(player: Player): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("account_picture", { player });
}

/** Where the kept picture came from. */
export type AvatarSource = "spotify" | "tidal" | "discord";

/** How the Discord sign-in (for the Discord picture) stands. */
export interface DiscordAccount {
  available: boolean;
  signed_in: boolean;
  waiting: boolean;
}

export function discordAccount(): Promise<DiscordAccount> {
  return invoke<DiscordAccount>("discord_account");
}

/** Opens Discord's sign-in in the browser (scope `identify`) and waits. Rejects with a
 * `SignInFailure` (lib/accounts.ts, signInFailure). */
export function discordSignIn(): Promise<void> {
  return invoke("discord_sign_in");
}

export function discordSignOut(): Promise<void> {
  return invoke("discord_sign_out");
}

/** The Discord picture as Discord has it now. Rejects as `accountPicture` does. */
export function discordPicture(): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("discord_picture");
}

/** The kept picture. `source` is null when the note about it is gone. */
export type SavedAvatar = { source: AvatarSource | null; bytes: Uint8Array };

/**
 * Keeps the chosen picture: a WebP of at most 32 KiB that the page made, and the service it came
 * from. Rejects with a string when the shell refuses it.
 */
export function avatarSave(source: AvatarSource, bytes: Uint8Array): Promise<void> {
  return invoke("avatar_save", bytes, { headers: { source } });
}

/** The kept picture, or null when none is kept. */
export async function avatarGet(): Promise<SavedAvatar | null> {
  const saved = await invoke<{ source: AvatarSource | null; bytes: number[] } | null>("avatar_get");
  return saved === null ? null : { source: saved.source, bytes: Uint8Array.from(saved.bytes) };
}

/** Removes the kept picture. */
export function avatarClear(): Promise<void> {
  return invoke("avatar_clear");
}

export function syncPresets(): Promise<Presets> {
  return invoke<Presets>("sync_presets");
}

/**
 * Makes the window the compact player, or the full window again. `onTop` keeps the compact
 * player above other windows. The full window never is.
 */
export function compactPlayer(on: boolean, onTop: boolean, glide = false): Promise<void> {
  return invoke("compact_player", { on, onTop, glide });
}

/** Writes a line to Orca's log, for an error the page caught. Never fails the caller. */
export function logPage(level: "error" | "warn" | "info", message: string): void {
  if (!("__TAURI_INTERNALS__" in window)) return;
  invoke("log_page", { level, message: message.slice(0, 2000) }).catch(() => {});
}

/** What "Send logs" would send. */
export interface LogsPreview {
  log: string;
  windows_build: string;
  version: string;
}

export function logsPreview(): Promise<LogsPreview> {
  return invoke<LogsPreview>("logs_preview");
}

/** Sends the log with the listener's words. Resolves with the service's reference. */
export function logsSend(note: string, replyTo: string): Promise<string> {
  return invoke<string>("logs_send", { note, replyTo });
}

/** A note about an earlier run of Orca that ended badly. */
export interface CrashNote {
  id: string;
  when_ms: number;
  kind: "panic" | "native";
  text: string;
}

export function crashPending(): Promise<CrashNote | null> {
  return invoke<CrashNote | null>("crash_pending");
}

export function crashSend(
  id: string,
  note: string,
  replyTo: string,
  withLog: boolean,
): Promise<string> {
  return invoke<string>("crash_send", { id, note, replyTo, withLog });
}

export function crashForget(id: string): Promise<void> {
  return invoke("crash_forget", { id });
}

/** One Pod in the usage counts. */
export interface PodCount {
  role: string;
  services: string;
  minutes: number;
  corrections: number;
  median_drift_ms: number;
}

/** What a usage report holds. */
export interface UsageCounts {
  version: string;
  windows_build: string;
  pods: PodCount[];
  searches: number;
  links_pasted: number;
  compact_player: number;
  crashes: number;
}

export interface UsageState {
  enabled: boolean;
  preview: UsageCounts;
}

export function usageState(): Promise<UsageState> {
  return invoke<UsageState>("usage_state");
}

export function usageSet(on: boolean): Promise<void> {
  return invoke("usage_set", { on });
}

/** Tells the shell the app's look, for the phone of Web Control (lib/remotetheme.ts). */
export function webControlTheme(theme: object): Promise<void> {
  return invoke("web_control_theme", { theme });
}

/** Whether this copy can show Orca in Discord, and whether Discord has it now. */
export interface DiscordState {
  available: boolean;
  shown: boolean;
  retrying: boolean;
  connection_failed: boolean;
}

/** What Discord is to show: on or off, and the Pod's head count as [people, seats], or null. */
export function discordSet(on: boolean, pod: readonly [number, number] | null): Promise<void> {
  return invoke("discord_set", { on, pod });
}

export function discordState(): Promise<DiscordState> {
  return invoke<DiscordState>("discord_state");
}

/** Opens one of the few outside addresses Orca knows by name, in the browser or mail program. */
export function openPage(page: "artist" | "support"): Promise<void> {
  return invoke("open_page", { page });
}

/** The short form of the Pod's invitation link. Rejects when the report service cannot keep it. */
export function linkShorten(link: string): Promise<string> {
  return invoke<string>("link_shorten", { link });
}

// --- The listener's library (lib/library.ts). Each fails with a `LibraryFailure`. ---

type ShelfPage = Paged<Shelf>;
type TrackPage = Paged<Hit>;

export function libraryState(player: Player): Promise<LibraryState> {
  return invoke<LibraryState>("library_state", { player });
}

export function libraryPlaylists(player: Player, from: string | null): Promise<ShelfPage> {
  return invoke<ShelfPage>("library_playlists", { player, from });
}

export function libraryAlbums(player: Player, from: string | null): Promise<ShelfPage> {
  return invoke<ShelfPage>("library_albums", { player, from });
}

export function libraryTracks(
  player: Player,
  kind: ShelfKind,
  id: string,
  from: string | null,
): Promise<TrackPage> {
  return invoke<TrackPage>("library_tracks", { player, kind, id, from });
}

export function libraryFind(player: Player, query: string): Promise<Found> {
  return invoke<Found>("library_find", { player, query });
}

export function libraryArtist(player: Player, id: string): Promise<Artist> {
  return invoke<Artist>("library_artist", { player, id });
}

export function libraryLiked(player: Player, ids: string[]): Promise<boolean[]> {
  return invoke<boolean[]>("library_liked", { player, ids });
}

/** Likes a track or takes the like back: a change on the listener's account, on their press. */
export function libraryLike(player: Player, id: string, on: boolean): Promise<void> {
  return invoke("library_like", { player, id, on });
}

/** Adds tracks to one of the listener's playlists, on their press. */
export function libraryAdd(player: Player, playlist: string, ids: string[]): Promise<void> {
  return invoke("library_add", { player, playlist, ids });
}

/** Whether friends are on, what is shown, and the Orca id. */
export function friendsState(): Promise<FriendsState> {
  return invoke<FriendsState>("friends_state");
}

/** Turns friends, online status and the Pod listing on or off. Tells the report service. */
export function friendsSet(choice: {
  on: boolean;
  showOnline: boolean;
  listPod: boolean;
  /** Left out, the choice stays as it was. */
  shareStats?: boolean;
  name: string;
  hue: number;
}): Promise<FriendsState> {
  return invoke<FriendsState>("friends_set", choice);
}

/** Deletes the Orca id and everything kept about it, on the service and here. */
export function friendsForget(): Promise<void> {
  return invoke("friends_forget");
}

export function friendsList(): Promise<FriendsPage> {
  return invoke<FriendsPage>("friends_list");
}

export function friendsCode(): Promise<FriendCode> {
  return invoke<FriendCode>("friends_code");
}

/** Asks to be friends, with a code someone gave or the id of someone in the Pod. */
/** Asks to be friends. Says whether a request went out or the two are friends. */
export function friendsAsk(by: { code?: string; id?: string }): Promise<Asked> {
  return invoke<Asked>("friends_ask", { code: by.code ?? null, id: by.id ?? null });
}

export function friendsAnswer(id: string, accept: boolean): Promise<void> {
  return invoke("friends_answer", { id, accept });
}

/** One friend's time together: the service's when both share stats, and this computer's. */
export function friendsStats(id: string): Promise<FriendStats> {
  return invoke<FriendStats>("friends_stats", { id });
}

/** This month's Pod time and the friend of the month. */
export function friendsSummary(): Promise<FriendsSummary> {
  return invoke<FriendsSummary>("friends_summary");
}

/** Ends a friendship, or takes back a request. */
export function friendsRemove(id: string): Promise<void> {
  return invoke("friends_remove", { id });
}

/** A friend's picture, or a listed host's. Empty when there is none. */
export function friendsPicture(id: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("friends_picture", { id });
}

/** The Pods their hosts listed under Join a Pod. */
export function listedPods(): Promise<ListedPod[]> {
  return invoke<ListedPod[]>("listed_pods");
}

/** The invitation of a listed Pod. The host chooses whether to approve joins. */
export function listedAsk(host: string): Promise<string> {
  return invoke<string>("listed_ask", { host });
}