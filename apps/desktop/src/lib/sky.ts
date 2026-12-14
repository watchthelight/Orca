// <wtl> project: orca | file: apps/desktop/src/lib/sky.ts | author: watchthelight </wtl>
// The live sky (docs/design/live-sky.md): the sun's elevation becomes the colours behind the
// window. Blue through the day, Orca's own Sunrise where the sun stands low in the morning or the
// evening, hard orange and red at the horizon, deep violet and then near black through the night,
// where the stars come out. The anchors below are keyed to the sun's elevation in degrees, the
// same scale the twilight bands use (0 horizon, -6 civil, -12 nautical, -18 astronomical). Between
// two anchors the colours are mixed in Oklab, so the ramp stays even and never greys in the middle.
//
// A sky is six colours from the side of the window the sun is on to the side away from it: the
// sky is lightest round the sun and deepest across from it. Which side that is comes from where
// the sun stands on the clock of the day (`skyVars`), so the light turns round the window with
// the sun.

/** Which of the foregrounds reads on a sky: the cool dark one on the blue of the day, the warm
 * dark one of Sunrise on a low sun, the pale one in the dark. */
export type Ink = "blue" | "warm" | "pale";

/** One sky: six gradient stops from the sun's side of the window to the far side, the flat colour
 * behind a compact window, the ground under the artwork, the foreground that reads on it, and how
 * far the stars are out. */
export interface Sky {
  stops: [string, string, string, string, string, string];
  backing: string;
  ground: string;
  ink: Ink;
  /** The sky is dark enough that text and controls read in the pale (luminous) foreground. */
  pale: boolean;
  /** How far the stars are out, 0 to 1. */
  stars: number;
}

type Rgb = [number, number, number];

interface Anchor {
  at: number; // sun elevation, degrees
  stops: [Rgb, Rgb, Rgb, Rgb, Rgb, Rgb];
  backing: Rgb;
  ground: Rgb;
  ink: Ink;
}

const rgb = (hex: string): Rgb => {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};
const stops = (a: string, b: string, c: string, d: string, e: string, f: string) =>
  [rgb(a), rgb(b), rgb(c), rgb(d), rgb(e), rgb(f)] as Anchor["stops"];

/** The elevation at which the sky is the static Sunrise, colour for colour (styles/tokens.css).
 * The dial rests the sun there while Sunrise shows (lib/dial.ts). */
export const SUNRISE_ELEVATION = 7;

/**
 * A time as a stylesheet gives it back, in milliseconds: "2000ms" and "2s" are the same time,
 * and a built stylesheet writes the shorter. Nothing that is a time gives 0.
 */
export function msOf(text: string): number {
  const found = /^\s*(\d*\.?\d+)(ms|s)\s*$/.exec(text);
  if (found === null) return 0;
  return Number(found[1]) * (found[2] === "s" ? 1000 : 1);
}

/** The stars begin to come out once the sun is this far under the horizon, where the sky is all
 * but black, and are all out at the second. */
const STARS_FROM = -15.5;
const STARS_FULL = -21;

// Brightest at the top of the list (high sun) to darkest (deep night). Each is a full sky.
const ANCHORS: Anchor[] = [
  {
    // High day: clear blue, pale round the sun and deeper away from it.
    at: 50,
    stops: stops("#cdeaff", "#a6d8fd", "#84c7fa", "#69b8f5", "#55aaef", "#479de8"),
    backing: rgb("#69b8f5"),
    ground: rgb("#1b1f22"),
    ink: "blue",
  },
  {
    // Day: a softer blue under a lower sun.
    at: 24,
    stops: stops("#e4f3fd", "#c4e3fb", "#a7d4f8", "#8fc6f3", "#7cbaed", "#6fafe6"),
    backing: rgb("#8fc6f3"),
    ground: rgb("#1b1f22"),
    ink: "blue",
  },
  {
    // Low day: the light round the sun has warmed, and the far sky is still a pale blue.
    at: 12,
    stops: stops("#fff7e2", "#fbf0dc", "#f1eae0", "#e2e3e6", "#cfdcee", "#bfd3ef"),
    backing: rgb("#f1eae0"),
    ground: rgb("#1a1e21"),
    ink: "warm",
  },
  {
    // Sunrise: Orca's own light, the six colours of the static Sunrise.
    at: SUNRISE_ELEVATION,
    stops: stops("#fffbe9", "#fff7d9", "#fff1d2", "#ffe8bf", "#f8d4ac", "#f2c8ae"),
    backing: rgb("#fff7d9"),
    ground: rgb("#171b1e"),
    ink: "warm",
  },
  {
    // Golden hour.
    at: 3,
    stops: stops("#ffeccf", "#ffd59a", "#ffb774", "#fb9459", "#e9774f", "#cf5f49"),
    backing: rgb("#ffd59a"),
    ground: rgb("#17191c"),
    ink: "warm",
  },
  {
    // The sun on the horizon: the aggressive band. Apricot over orange over red into magenta.
    at: 0,
    stops: stops("#ffd9a8", "#ffab6b", "#f97857", "#e2524f", "#b83c5e", "#7c2f61"),
    backing: rgb("#ff9a66"),
    ground: rgb("#141015"),
    ink: "warm",
  },
  {
    // Civil dusk: red and rose falling into violet.
    at: -4,
    stops: stops("#e98a63", "#d05f5f", "#a9456a", "#7c3568", "#512a60", "#331f4b"),
    backing: rgb("#8a3f62"),
    ground: rgb("#0f0c16"),
    ink: "pale",
  },
  {
    // Blue hour: magenta into deep indigo.
    at: -9,
    stops: stops("#7a3a66", "#5a3064", "#43285e", "#312453", "#241f45", "#1b1a38"),
    backing: rgb("#3a285c"),
    ground: rgb("#0b0a14"),
    ink: "pale",
  },
  {
    // Astronomical: deep navy.
    at: -15,
    stops: stops("#221d3b", "#1a1830", "#141427", "#0f111f", "#0b0d18", "#080a13"),
    backing: rgb("#141427"),
    ground: rgb("#07080f"),
    ink: "pale",
  },
  {
    // Night: all but black, with the last of the blue on the side the sun went down on.
    at: -18,
    stops: stops("#10101e", "#0b0c17", "#080911", "#06070d", "#04050a", "#030407"),
    backing: rgb("#080911"),
    ground: rgb("#040508"),
    ink: "pale",
  },
];

// sRGB <-> Oklab (Bjorn Ottosson's transform), so the mix follows how the eye sees lightness.
const toLin = (c: number): number => {
  const s = c / 255;
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
const toSrgb = (c: number): number => {
  const s = c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055;
  return Math.round(Math.min(1, Math.max(0, s)) * 255);
};
const toOklab = ([r, g, b]: Rgb): Rgb => {
  const lr = toLin(r), lg = toLin(g), lb = toLin(b);
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
};
const fromOklab = ([L, A, B]: Rgb): Rgb => {
  const l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3;
  const m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3;
  const s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3;
  return [
    toSrgb(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
    toSrgb(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
    toSrgb(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
  ];
};

const hex = ([r, g, b]: Rgb): string =>
  "#" + [r, g, b].map((c) => c.toString(16).padStart(2, "0")).join("");

const mix = (a: Rgb, b: Rgb, t: number): Rgb => {
  const x = toOklab(a), y = toOklab(b);
  return fromOklab([x[0] + (y[0] - x[0]) * t, x[1] + (y[1] - x[1]) * t, x[2] + (y[2] - x[2]) * t]);
};

/** The sky for one sun elevation, mixed between the two anchors it falls between. */
export function skyAt(elevation: number): Sky {
  const first = ANCHORS[0]!;
  const last = ANCHORS[ANCHORS.length - 1]!;
  let hi: Anchor = first;
  let lo: Anchor = last;
  if (elevation >= first.at) {
    hi = first;
    lo = first;
  } else if (elevation <= last.at) {
    hi = last;
    lo = last;
  } else {
    for (let i = 0; i < ANCHORS.length - 1; i++) {
      const a = ANCHORS[i]!;
      const b = ANCHORS[i + 1]!;
      if (elevation <= a.at && elevation >= b.at) {
        hi = a;
        lo = b;
        break;
      }
    }
  }
  const t = hi.at === lo.at ? 0 : (hi.at - elevation) / (hi.at - lo.at);
  const s = hi.stops.map((stop, i) => hex(mix(stop, lo.stops[i]!, t))) as Sky["stops"];
  // The foreground turns at the mid point of a step: pale half way into civil dusk, and from
  // the warm dark one to the cool one half way between the low day and the blue.
  const ink = t < 0.5 ? hi.ink : lo.ink;
  const out = Math.min(1, Math.max(0, (STARS_FROM - elevation) / (STARS_FROM - STARS_FULL)));
  return {
    stops: s,
    backing: hex(mix(hi.backing, lo.backing, t)),
    ground: hex(mix(hi.ground, lo.ground, t)),
    ink,
    pale: ink === "pale",
    stars: out * out * (3 - 2 * out),
  };
}

/**
 * Paints the sky for one sun elevation onto an element's colour variables (the document root by
 * default), which the body's gradient and backing read. `bearing` is where the sun stands on
 * the clock of the day, in degrees clockwise from the top (lib/dial.ts): the light side of the
 * window is that side. Without one the light keeps the side the static Sunrise has. Returns the
 * sky it drew.
 */
export function applySky(
  elevation: number,
  bearing: number | null = null,
  root: HTMLElement = document.documentElement,
): Sky {
  const sky = skyAt(elevation);
  const vars = skyVars(sky, bearing);
  for (const name in vars) root.style.setProperty(name, vars[name]!);
  if (bearing === null) root.style.removeProperty("--sky-angle");
  return sky;
}

/** The CSS the live sky sets on the carrier element, from a sky and the side the sun is on. The
 * gradient runs away from the sun, so its angle is the sun's bearing turned half round. */
export function skyVars(sky: Sky, bearing: number | null = null): Record<string, string> {
  const [a, b, c, d, e, f] = sky.stops;
  const vars: Record<string, string> = {
    "--sun-light": a,
    "--sun-pale": b,
    "--sun-ivory": c,
    "--sun-apricot": d,
    "--sun-peach": e,
    "--sun-blush": f,
    "--sky-backing": sky.backing,
    "--art-ground": sky.ground,
    "--stars": sky.stars.toFixed(3),
  };
  if (bearing !== null) vars["--sky-angle"] = `${((((bearing + 180) % 360) + 360) % 360).toFixed(2)}deg`;
  return vars;
}
