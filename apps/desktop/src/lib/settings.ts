// <wtl> project: orca | file: apps/desktop/src/lib/settings.ts | author: watchthelight </wtl>
// The parts of Settings that are decisions rather than drawing (screens/Settings.svelte): its
// categories, which one each way in opens, and what a typed place for the sky comes to.

/** The categories in the sidebar, in their order. */
export const PANES = ["profile", "player", "sky", "friends", "privacy", "updates", "help"] as const;
export type Pane = (typeof PANES)[number];

/** Where Settings was opened from. Only the update button in the title bar goes to Updates,
 * whether or not an update is waiting; Friends opens its own category; everything else opens
 * at the start of the list. */
export type Entry = "home" | "pod" | "friends" | "update";

export function paneFor(entry: Entry): Pane {
  if (entry === "update") return "updates";
  if (entry === "friends") return "friends";
  return "profile";
}

/** The category before or after `pane` for the arrow keys, wrapping round, and the first and
 * last for Home and End. */
export function step(pane: Pane, key: string): Pane | null {
  const at = PANES.indexOf(pane);
  if (key === "ArrowDown") return PANES[(at + 1) % PANES.length]!;
  if (key === "ArrowUp") return PANES[(at - 1 + PANES.length) % PANES.length]!;
  if (key === "Home") return PANES[0];
  if (key === "End") return PANES[PANES.length - 1]!;
  return null;
}

/** What two typed fields come to: a place, both cleared, or why they cannot be kept. Both
 * fields are judged together, and a field must be a number and nothing else: "34oops" is not
 * 34. */
export type Place =
  | { kind: "place"; lat: number; lon: number }
  | { kind: "clear" }
  | { kind: "both" }
  | { kind: "range" };

const NUMBER = /^[+-]?(\d+(\.\d*)?|\.\d+)$/;

export function readPlace(latText: string, lonText: string): Place {
  const lat = latText.trim();
  const lon = lonText.trim();
  if (lat === "" && lon === "") return { kind: "clear" };
  if (lat === "" || lon === "") return { kind: "both" };
  if (!NUMBER.test(lat) || !NUMBER.test(lon)) return { kind: "range" };
  const a = Number(lat);
  const b = Number(lon);
  if (!(a >= -90 && a <= 90) || !(b >= -180 && b <= 180)) return { kind: "range" };
  return { kind: "place", lat: a, lon: b };
}

/** What became of a name saved in Settings: null when it was kept and, in a Pod, shown there.
 *  Otherwise whether this computer kept it, and why it was not kept or not shown, in words. */
export type NameResult = null | { kept: boolean; why: string };
