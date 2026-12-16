// <wtl> project: orca | file: apps/desktop/src/lib/profile.ts | author: watchthelight </wtl>
// What the listener chose and Orca remembers between runs: the music player, the name the
// other side sees, the color of their avatar, how they like the window, and whether they saw
// the intro. It is kept in the
// window's own storage on this computer and goes nowhere except, name and color, to the other
// side of a Pod.
import { introOwed, type IntroOwed } from "./intro";
import { isPlayer, type Player } from "./players";

const PLAYER = "orca.player";
const NAME = "orca.name";
const HUE = "orca.hue";
const QUEUE_HIDDEN = "orca.queue-hidden";
const COMPACT_ON_TOP = "orca.compact-on-top";
const TRAY_TOLD = "orca.tray-told";

/** The longest name the protocol carries, in characters. */
export const MAX_NAME = 40;

export function storedPlayer(): Player | null {
  const value = localStorage.getItem(PLAYER);
  return isPlayer(value) ? value : null;
}

export function storePlayer(player: Player): void {
  localStorage.setItem(PLAYER, player);
}

export function storedName(): string {
  return (localStorage.getItem(NAME) ?? "").trim();
}

export function storeName(name: string): void {
  localStorage.setItem(NAME, name.trim());
}

/** Whether `name` can be sent as it is. */
export function nameFits(name: string): boolean {
  const length = Array.from(name.trim()).length;
  return length >= 1 && length <= MAX_NAME;
}

/** The avatar's hue, 0 to 359. Drawn once and kept. */
export function storedHue(): number {
  const kept = Number.parseInt(localStorage.getItem(HUE) ?? "", 10);
  if (Number.isSafeInteger(kept) && kept >= 0 && kept < 360) return kept;
  const drawn = Math.floor(Math.random() * 360);
  localStorage.setItem(HUE, String(drawn));
  return drawn;
}

export function queueHidden(): boolean {
  return localStorage.getItem(QUEUE_HIDDEN) === "1";
}

export function storeQueueHidden(hidden: boolean): void {
  localStorage.setItem(QUEUE_HIDDEN, hidden ? "1" : "0");
}

/** Whether the compact player is kept above other windows. Off until it is asked for. */
export function compactOnTop(): boolean {
  return localStorage.getItem(COMPACT_ON_TOP) === "1";
}

export function storeCompactOnTop(onTop: boolean): void {
  localStorage.setItem(COMPACT_ON_TOP, onTop ? "1" : "0");
}

/** Whether this listener has read that closing the window during a Pod sends Orca to the tray. */
export function trayTold(): boolean {
  return localStorage.getItem(TRAY_TOLD) === "1";
}

export function storeTrayTold(): void {
  localStorage.setItem(TRAY_TOLD, "1");
}

const INTRO_SEEN = "orca.intro-seen";
/** The version whose intro was last shown. A version that brings a new intro raises it. */
export const INTRO_VERSION = "2.0.0";

/** What of the intro this listener still has to see (lib/intro.ts). Somebody who finished an
 * intro before 2.0 sees the whole of it once more, on the first start of 2.0. */
export function introStillOwed(): IntroOwed {
  return introOwed(localStorage.getItem(INTRO_SEEN), INTRO_VERSION);
}

export function storeIntroSeen(): void {
  localStorage.setItem(INTRO_SEEN, INTRO_VERSION);
}

const UPDATE_CHECKS = "orca.updateChecks";

/** Whether Orca looks for a new version by itself, at start and once a day. On until switched off. */
export function updateChecks(): boolean {
  return localStorage.getItem(UPDATE_CHECKS) !== "0";
}

export function storeUpdateChecks(on: boolean): void {
  localStorage.setItem(UPDATE_CHECKS, on ? "1" : "0");
}

// The live sky (lib/sky.ts, docs/design/live-sky.md): whether it is on, and the place it uses to
// put the sun. Both are kept on this computer only and never sent anywhere. Off until turned on.
const SKY_LIVE = "sky.live";
const SKY_LAT = "sky.lat";
const SKY_LON = "sky.lon";

/** Whether the sky follows the sun. Off unless the listener turned it on. */
export function skyLive(): boolean {
  return localStorage.getItem(SKY_LIVE) === "1";
}

export function storeSkyLive(on: boolean): void {
  localStorage.setItem(SKY_LIVE, on ? "1" : "0");
}

/** The place the sky uses, or null when none is set. */
export function skyPlace(): { lat: number; lon: number } | null {
  const lat = Number.parseFloat(localStorage.getItem(SKY_LAT) ?? "");
  const lon = Number.parseFloat(localStorage.getItem(SKY_LON) ?? "");
  if (!Number.isFinite(lat) || !Number.isFinite(lon)) return null;
  if (lat < -90 || lat > 90 || lon < -180 || lon > 180) return null;
  return { lat, lon };
}

export function storeSkyPlace(lat: number, lon: number): void {
  localStorage.setItem(SKY_LAT, String(lat));
  localStorage.setItem(SKY_LON, String(lon));
}

export function clearSkyPlace(): void {
  localStorage.removeItem(SKY_LAT);
  localStorage.removeItem(SKY_LON);
}

// A time of day the listener set the sun to by hand, on the dial in the title bar
// (chrome/Sundial.svelte, docs/design/sun-dial.md). While one is kept, the sky shows that time
// and not the present. Kept on this computer like the rest.
const SKY_HELD = "sky.held";

/** The time the sun was set to by hand, in minutes after midnight, or null when it was not. */
export function skyHeld(): number | null {
  const minutes = Number.parseFloat(localStorage.getItem(SKY_HELD) ?? "");
  if (!Number.isFinite(minutes) || minutes < 0 || minutes >= 1440) return null;
  return minutes;
}

export function storeSkyHeld(minutes: number | null): void {
  if (minutes === null) localStorage.removeItem(SKY_HELD);
  else localStorage.setItem(SKY_HELD, String(Math.round(minutes * 100) / 100));
}

// Whether the cover of the track that plays lights the window (lib/coverlight.svelte.ts). On
// unless the listener turned it off, as it was before there was a choice.
const COVER_LIGHT = "cover.light";

export function coverLightKept(): boolean {
  return localStorage.getItem(COVER_LIGHT) !== "0";
}

export function storeCoverLight(on: boolean): void {
  localStorage.setItem(COVER_LIGHT, on ? "1" : "0");
}

// Whether Orca shows in Discord's activity status (crates/app/src/discord.rs). Off until the
// listener turns it on: it tells the people who see their Discord status that they use Orca.
const DISCORD = "discord.presence";

export function discordKept(): boolean {
  return localStorage.getItem(DISCORD) === "1";
}

export function storeDiscord(on: boolean): void {
  localStorage.setItem(DISCORD, on ? "1" : "0");
}
