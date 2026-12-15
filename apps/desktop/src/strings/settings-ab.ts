// <wtl> project: orca | file: apps/desktop/src/strings/settings-ab.ts | author: watchthelight </wtl>
// PREVIEW ONLY: pair 2 of the Settings A/B pairs (docs/design/settings-ab.md, lib/preview.ts).
// 2a keeps a line of help under each control and shortens it. 2b keeps help only where it
// changes a decision, prevents a mistake or explains a recovery. Both say once, in one place,
// what became of a saved name. An empty text means the line is not shown.
import type { Variant } from "../lib/preview";
import type { friends as friendsBase } from "./friends";
import type { help as helpBase } from "./help";
import type { picture as pictureBase } from "./picture";
import type { settings as settingsBase } from "./settings";

/** The base strings with each text widened to string, so a variant may say it otherwise. */
type Loose<T> = { [K in keyof T]: T[K] extends string ? string : T[K] };
type Settings = Loose<typeof settingsBase>;
type Friends = typeof friendsBase;

/** What became of a saved name, worded for one variant. `null` for the current Settings. */
export interface NameWords {
  /** Under the field before a save, and again once the field is typed in. */
  hint: (inPod: boolean) => string;
  saved: (inPod: boolean) => string;
  /** Kept on this computer; the Pod refused it. */
  refused: (reason: string) => string;
  notSaved: (reason: string) => string;
}

const nameA: NameWords = {
  hint: (inPod) =>
    inPod
      ? "The people in your Pod see this name. A new one shows in this Pod at once."
      : "The people in your Pods see this name. A new one shows from your next Pod.",
  saved: (inPod) => (inPod ? "Saved. The people in this Pod see it now." : "Saved. It shows from your next Pod."),
  refused: (reason) =>
    `Saved on this computer. This Pod kept your old name (${reason}). The new one shows from your next Pod.`,
  notSaved: (reason) => `Not saved (${reason}). Try again.`,
};

const nameB: NameWords = {
  hint: (inPod) => (inPod ? "Shows in this Pod at once." : "Shows from your next Pod."),
  saved: (inPod) => (inPod ? "Saved. Your Pod sees it now." : "Saved. Shows from your next Pod."),
  refused: (reason) => `Saved here, not in this Pod (${reason}). Shows from your next Pod.`,
  notSaved: (reason) => `Not saved (${reason}). Try again.`,
};

export function nameWords(variant: Variant): NameWords | null {
  return variant === "a" ? nameA : variant === "b" ? nameB : null;
}

const settingsA: Partial<Settings> = {
  skyLiveLine: "The light behind the window follows the sun where you are. It needs your place.",
  coverLightLine: "While a track plays, its cover lights the window. Off, the sky stays.",
  skyPlaceLine: "Your place stays on this computer. Orca uses it only to place the sun.",
  autoChecksLine:
    "At startup and once a day, Orca asks GitHub for a newer version. Nothing installs until you press Install.",
  installUpdateLine: "Downloads from GitHub, checks the signature, then restarts Orca.",
  accountsLine: "For your TIDAL library. Sign-in opens in your browser, and Orca never sees your password.",
  matchesLine: "Matches between Spotify and TIDAL tracks, kept on this computer.",
  discordLine:
    "Discord shows Orca, and \"In a Pod, 3 of 8\" while you're in one. Never a track or a name. Nothing goes to Orca's services.",
  discordWaiting: "Discord isn't running or hasn't answered. Orca shows there once it does.",
};

const settingsB: Partial<Settings> = {
  skyLiveLine: "",
  coverLightLine: "Off: the sky stays while you listen.",
  skyPlaceLine: "Stays on this computer.",
  autoChecksLine: "Nothing installs until you press Install.",
  installUpdateLine: "Orca restarts to finish.",
  accountsLine: "Opens in your browser. Orca never sees your password.",
  matchesLine: "",
  discordLine: "Discord shows Orca and \"In a Pod, 3 of 8\". Never a track or a name.",
  discordWaiting: "Waiting for Discord.",
};

export function settingsWords(variant: Variant, base: typeof settingsBase): Settings {
  if (variant === "current") return base;
  return { ...base, ...(variant === "a" ? settingsA : settingsB) } as Settings;
}

const friendsA: Partial<Friends> = {
  settingsLine:
    "Orca's report service keeps your name, color, picture, friends and online status. It gets what you play only if you keep time together (below).",
  listPodLine:
    "Anyone using Orca sees your name, color, picture and service, and can ask to join. You let each person in.",
  shareStatsLine:
    "Only with friends who turn this on too. Orca's service keeps your time, Pods, days and the songs you played together. Off deletes them from the service, for you and for those friends. Each computer keeps its own count.",
  forgetLine:
    "Deletes your friends, requests and time together, from Orca's service and this computer. Turning friends on again makes a new id.",
  removeLine:
    "Deletes your time together from Orca's service and this computer. Their computer keeps its own count. A new code makes you friends again.",
  codeLine: "Give it to someone you want as a friend. It works for a day.",
  none: "No friends yet. Add someone with their code, or give them yours.",
};

const friendsB: Partial<Friends> = {
  settingsLine:
    "Orca's service keeps your name, color, picture, friends and online status. Not what you play, unless you keep time together.",
  listPodLine: "Anyone using Orca can see it and ask to join. You let each person in.",
  shareStatsLine:
    "Only with friends who turn it on too. Off deletes it from Orca's service, for you and those friends.",
  forgetLine: "Deletes your friends, requests and time together, here and on Orca's service.",
  removeLine: "Deletes your time together here and on Orca's service. Their computer keeps its own count.",
  codeLine: "Works for a day.",
  none: "No friends yet. Add someone with their code.",
};

export function friendsWords(variant: Variant, base: Friends): Friends {
  if (variant === "current") return base;
  return { ...base, ...(variant === "a" ? friendsA : friendsB) } as Friends;
}

type Help = typeof helpBase;

const helpA: Partial<Help> = {
  usageLine:
    "Once a day at most: how many Pods, how long, which services, how well they kept time, which features. No name, account or id.",
  sendLogsLine: "Describe what went wrong; Orca's log goes with it. You see the log before it's sent.",
};

const helpB: Partial<Help> = {
  usageLine: "Once a day: Pod counts and lengths, services, timing and features used. No name, account or id.",
  sendLogsLine: "",
};

export function helpWords(variant: Variant, base: Help): Help {
  if (variant === "current") return base;
  return { ...base, ...(variant === "a" ? helpA : helpB) } as Help;
}

type Picture = typeof pictureBase;

export function pictureWords(variant: Variant, base: Picture): Picture {
  if (variant === "b") return { ...base, line: "" };
  return base;
}
