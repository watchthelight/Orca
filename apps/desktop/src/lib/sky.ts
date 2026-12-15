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
//
// One foreground has to read on all six colours, because text stands on every part of the window.
// No foreground reads on a colour of middling lightness, and a sky that ran from apricot to
// magenta had such colours at every hour near the horizon. So the sky turns at the horizon
// (`TURN`): above it every colour is light enough for the dark foreground, under it every colour
// is dark enough for the pale one, and nothing is mixed across. sky.test.ts holds the contrast at
// every elevation.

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

/** The elevation the sky turns at, from the last of the light to the first of the dark: the
 * horizon. At it and above, the sky is the light one. */
export const TURN = 0;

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
    // Golden hour: apricot round the sun and orange away from it.
    at: 3,
    stops: stops("#ffeccf", "#ffdcab", "#ffc98b", "#ffb774", "#fda667", "#fc9b5f"),
    backing: rgb("#ffd59a"),
    ground: rgb("#17191c"),
    ink: "warm",
  },
  {
    // The sun on the horizon, the last of the light: hard orange from side to side. It is as
    // deep as a sky may be under the dark foreground.
    at: TURN,
    stops: stops("#ffd9a8", "#ffc083", "#ffab6b", "#fea365", "#fd9e61", "#fc9b5f"),
    backing: rgb("#ffab6b"),
    ground: rgb("#141015"),
    ink: "warm",
  },
  {
    // The sun just under the horizon, the first of the dark: the red of the afterglow on the
    // sun's side, falling through rose into violet. It is as light as a sky may be under the
    // pale foreground.
    at: TURN,
    stops: stops("#b43a4e", "#a93a5c", "#963763", "#7c3063", "#5e2b5f", "#452554"),
    backing: rgb("#963763"),
    ground: rgb("#110d15"),
    ink: "pale",
  },
  {
    // Civil dusk: rose falling into violet.
    at: -4,
    stops: stops("#9c3a5e", "#853664", "#6c3166", "#562b60", "#402556", "#331f4b"),
    backing: rgb("#6c3166"),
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

/** Two colours mixed in Oklab, as the sky itself is mixed: `part` of the way from the first. */
export function mixColour(from: string, to: string, part: number): string {
  return hex(mix(rgb(from), rgb(to), part));
}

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
      // The two skies at the turn are not mixed: the one above it ends there and the one under
      // it begins.
      if (a.at === b.at) continue;
      if (elevation <= a.at && elevation >= b.at && (elevation >= TURN || a.at <= TURN)) {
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
 * A sky part of the way from one to another, 0 to 1, colour for colour in Oklab. The foreground
 * and the stars are the second sky's: whoever draws the way across says when the foreground
 * changes (lib/livesky.ts).
 */
export function mixSky(from: Sky, to: Sky, t: number): Sky {
  const part = Math.min(1, Math.max(0, t));
  const between = (a: string, b: string): string => hex(mix(rgb(a), rgb(b), part));
  return {
    stops: from.stops.map((stop, i) => between(stop, to.stops[i]!)) as Sky["stops"],
    backing: between(from.backing, to.backing),
    ground: between(from.ground, to.ground),
    ink: to.ink,
    pale: to.pale,
    stars: to.stars,
  };
}

/**
 * Paints a sky onto an element's colour variables (the document root by default), which the
 * body's gradient and backing read. `bearing` is where the sun stands on the clock of the day,
 * in degrees clockwise from the top (lib/dial.ts): the light side of the window is that side.
 * Without one the light keeps the side the static Sunrise has.
 */
export function paintSky(
  sky: Sky,
  bearing: number | null = null,
  root: HTMLElement = document.documentElement,
): void {
  const vars = skyVars(sky, bearing);
  for (const name in vars) root.style.setProperty(name, vars[name]!);
  if (bearing === null) root.style.removeProperty("--sky-angle");
}

/** Paints the sky for one sun elevation, as `paintSky` does. Returns the sky it drew. */
export function applySky(
  elevation: number,
  bearing: number | null = null,
  root: HTMLElement = document.documentElement,
): Sky {
  const sky = skyAt(elevation);
  paintSky(sky, bearing, root);
  return sky;
}

/**
 * The foregrounds, as styles/tokens.css has them for each sky (lib/sky.test.ts holds the two
 * together): the strong one, the soft one as it was drawn, and the two tints a row can lie
 * under, on hover and as the row that plays.
 */
export const INKS: Record<Ink, { fg: string; soft: string; wash: string; washStrong: string }> = {
  warm: { fg: "#49372d", soft: "#6b5749", wash: "rgb(73 55 45 / 0.06)", washStrong: "rgb(73 55 45 / 0.11)" },
  blue: { fg: "#102037", soft: "#34495f", wash: "rgb(22 46 78 / 0.07)", washStrong: "rgb(22 46 78 / 0.13)" },
  pale: {
    fg: "#ece7df",
    soft: "rgb(236 231 223 / 0.78)",
    wash: "rgb(255 255 255 / 0.07)",
    washStrong: "rgb(255 255 255 / 0.14)",
  },
};

/** What WCAG asks of ordinary text against its ground. The soft foreground carries 12 px text
 * (times, states, the version), so it is held to this too. */
export const TEXT_CONTRAST = 4.5;

type Rgba = [number, number, number, number];

/** A colour as tokens.css writes it: `#rrggbb`, or `rgb(r g b / a)` with its strength. */
export function colourOf(text: string): Rgba {
  const six = /^#([0-9a-f]{6})$/i.exec(text.trim());
  if (six !== null) return [...rgb(`#${six[1]!}`), 1];
  const found = /^rgb\((\d+) (\d+) (\d+)(?: \/ ([\d.]+))?\)$/.exec(text.trim());
  if (found === null) throw new Error(`not a colour: ${text}`);
  return [Number(found[1]), Number(found[2]), Number(found[3]), Number(found[4] ?? 1)];
}

/** One colour laid over a solid one. */
const over = ([r, g, b, a]: Rgba, ground: Rgb): Rgb => [
  r * a + ground[0] * (1 - a),
  g * a + ground[1] * (1 - a),
  b * a + ground[2] * (1 - a),
];

const luminance = (colour: Rgb): number => {
  const [r, g, b] = colour.map((c) => toLin(c)) as Rgb;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** The contrast of a foreground on a solid ground, by the WCAG formula. A foreground that is
 * not solid is laid over the ground first. */
export function contrastOn(fg: Rgba, ground: Rgb): number {
  const a = luminance(over(fg, ground));
  const b = luminance(ground);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

/** Two colours mixed as CSS `color-mix(in srgb, a part, b)` mixes them: channel by channel,
 * each weighed by its own strength. */
export function mixInk(a: Rgba, b: Rgba, part: number): Rgba {
  const alpha = a[3] * part + b[3] * (1 - part);
  if (alpha === 0) return [0, 0, 0, 0];
  const at = (i: 0 | 1 | 2): number => (a[i] * a[3] * part + b[i] * b[3] * (1 - part)) / alpha;
  return [at(0), at(1), at(2), alpha];
}

/** The foregrounds read once into numbers: these are asked for on every frame the sun is turned. */
const READ = Object.fromEntries(
  (Object.keys(INKS) as Ink[]).map((ink) => [
    ink,
    {
      fg: colourOf(INKS[ink].fg),
      soft: colourOf(INKS[ink].soft),
      wash: colourOf(INKS[ink].wash),
      washStrong: colourOf(INKS[ink].washStrong),
    },
  ]),
) as Record<Ink, { fg: Rgba; soft: Rgba; wash: Rgba; washStrong: Rgba }>;

/** A little over the mark, so that rounding in the browser's own mix does not fall under it. */
const HELD = TEXT_CONTRAST + 0.05;

/** Whether a foreground reads on every ground of a sky, each under a tint of this strength. */
function reads(fg: Rgba, tint: Rgba, strength: number, grounds: readonly Rgb[], bare: boolean): boolean {
  const under: Rgba = [tint[0], tint[1], tint[2], tint[3] * strength];
  for (const ground of grounds) {
    if (bare && contrastOn(fg, ground) < HELD) return false;
    if (contrastOn(fg, over(under, ground)) < HELD) return false;
  }
  return true;
}

const groundsOf = (sky: Sky): Rgb[] => [...sky.stops, sky.backing].map(rgb);

/**
 * How much of their strength the row tints keep on this sky, 0 to 1 in tenths. A tint moves
 * the ground toward the foreground's side, so text on a tinted row reads worse than beside it.
 * Where the sky is as deep as it gets under its foreground the tint steps back, so the strong
 * foreground still reads on the row that plays, which keeps its mark.
 */
export function holdOf(sky: Sky): number {
  return holdOn(sky.ink, groundsOf(sky));
}

function holdOn(ink: Ink, grounds: readonly Rgb[]): number {
  const { fg, washStrong } = READ[ink];
  for (let tenths = 10; tenths > 0; tenths -= 1) {
    if (reads(fg, washStrong, tenths / 10, grounds, false)) return tenths / 10;
  }
  return 0;
}

/**
 * How far the soft foreground has to go toward the strong one on this sky, in whole percent,
 * so that small text in it reads: on every colour of the sky, bare and under the tint of a row
 * the pointer is on. 0 leaves the soft foreground as it was drawn. Where the sky is as deep as
 * it gets under its foreground, at the horizon and at high noon, the soft one all but becomes
 * the strong one, and the difference between them is carried by size and weight alone.
 */
export function firmOf(sky: Sky): number {
  const grounds = groundsOf(sky);
  return firmOn(sky.ink, grounds, holdOn(sky.ink, grounds));
}

function firmOn(ink: Ink, grounds: readonly Rgb[], hold: number): number {
  const { fg, soft, wash } = READ[ink];
  const passes = (percent: number): boolean => reads(mixInk(fg, soft, percent / 100), wash, hold, grounds, true);
  if (passes(0)) return 0;
  // The nearer the strong foreground, the better it reads: the least that passes is found by
  // halving, in seven steps, where trying every percent took up to a hundred.
  let fails = 0;
  let holds = 100;
  while (holds - fails > 1) {
    const middle = (fails + holds) >> 1;
    if (passes(middle)) holds = middle;
    else fails = middle;
  }
  return holds;
}

/** The CSS the live sky sets on the carrier element, from a sky and the side the sun is on. The
 * gradient runs away from the sun, so its angle is the sun's bearing turned half round. */
export function skyVars(sky: Sky, bearing: number | null = null): Record<string, string> {
  const [a, b, c, d, e, f] = sky.stops;
  const grounds = groundsOf(sky);
  const hold = holdOn(sky.ink, grounds);
  const firm = firmOn(sky.ink, grounds, hold);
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
    "--soft-firm": `${firm}%`,
    "--tint-hold": String(hold),
  };
  if (bearing !== null) vars["--sky-angle"] = `${((((bearing + 180) % 360) + 360) % 360).toFixed(2)}deg`;
  return vars;
}
