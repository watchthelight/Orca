// <wtl> project: orca | file: apps/desktop/src/lab/art/index.ts | author: watchthelight </wtl>
// Test covers, for the design laboratory and for the simulated player on the development
// server. Six are drawn, one for each track of the engine's simulated catalog, and between
// them they are muted, dark, bright, saturated, one hue and warm. Any other title gets two
// flat shapes in a hue the title picks. None belongs to a record, and none is in a built page.
import type { ArtSource } from "../../lib/art";
import blueHour from "./blue-hour.svg";
import horizon from "./horizon.svg";
import lowTide from "./low-tide.svg";
import nightDrive from "./night-drive.svg";
import paperLanterns from "./paper-lanterns.svg";
import weightless from "./weightless.svg";

const drawn: Record<string, string> = {
  "A distant horizon": horizon,
  "Blue hour": blueHour,
  Weightless: weightless,
  "Night drive": nightDrive,
  "Low tide": lowTide,
  "Paper lanterns": paperLanterns,
};

/** A title that stands for a track nobody has a cover of. */
const bare = new Set(["Harbour lights"]);

function made(title: string): string {
  let hue = 0;
  for (const letter of title) hue = (hue * 31 + (letter.codePointAt(0) ?? 0)) % 360;
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="600" height="600" viewBox="0 0 600 600">` +
    `<rect width="600" height="600" fill="hsl(${hue} 30% 36%)"/>` +
    `<circle cx="${180 + (hue % 240)}" cy="${210 + (hue % 150)}" r="150" ` +
    `fill="hsl(${(hue + 40) % 360} 44% 64%)"/>` +
    `<rect y="440" width="600" height="160" fill="hsl(${hue} 34% 22%)"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

/** The test cover of a title, or null for the one that has none. */
export function coverOf(title: string): string | null {
  if (bare.has(title)) return null;
  return drawn[title] ?? made(title);
}

export const labArt: ArtSource = {
  thumb: (track) => Promise.resolve(coverOf(track.title)),
  current: (item) => Promise.resolve(coverOf(item.track.title)),
  release: () => {},
};
