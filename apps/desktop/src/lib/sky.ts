// <wtl> project: orca | file: apps/desktop/src/lib/sky.ts | author: watchthelight </wtl>
// The live sky (docs/design/live-sky.md): the sun's elevation becomes the colours behind the
// window, warm and bright by day, hard orange and red at the horizon, deep violet and then near
// dark through the night. The anchors below are keyed to the sun's elevation in degrees, the same
// scale the twilight bands use (0 horizon, -6 civil, -12 nautical, -18 astronomical). Between two
// anchors the colours are mixed in Oklab, so the ramp stays even and never greys in the middle.

/** One sky: six gradient stops from the top of the window to the bottom, the flat colour behind a
 * compact window, the ground under the artwork, and whether the foreground must turn pale to stay
 * legible. */
export interface Sky {
  stops: [string, string, string, string, string, string];
  backing: string;
  ground: string;
  /** The sky is dark enough that text and controls read in the pale (luminous) foreground. */
  pale: boolean;
}

type Rgb = [number, number, number];

interface Anchor {
  at: number; // sun elevation, degrees
  stops: [Rgb, Rgb, Rgb, Rgb, Rgb, Rgb];
  backing: Rgb;
  ground: Rgb;
  pale: boolean;
}

const rgb = (hex: string): Rgb => {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};
const stops = (a: string, b: string, c: string, d: string, e: string, f: string) =>
  [rgb(a), rgb(b), rgb(c), rgb(d), rgb(e), rgb(f)] as Anchor["stops"];

// Brightest at the top of the list (high sun) to darkest (deep night). Each is a full sky.
const ANCHORS: Anchor[] = [
  {
    // High day: warm, bright, pale. Orca's daylight.
    at: 50,
    stops: stops("#fffdf6", "#fff8e8", "#fff1d8", "#ffe9c8", "#fbddba", "#f4d2b2"),
    backing: rgb("#fff6df"),
    ground: rgb("#1b1f22"),
    pale: false,
  },
  {
    // Low day.
    at: 12,
    stops: stops("#fff7ea", "#ffeccb", "#ffdfac", "#ffd09a", "#f7bd92", "#eeae8f"),
    backing: rgb("#ffeccb"),
    ground: rgb("#1a1d20"),
    pale: false,
  },
  {
    // Golden hour.
    at: 4,
    stops: stops("#ffeccf", "#ffd59a", "#ffb774", "#fb9459", "#e9774f", "#cf5f49"),
    backing: rgb("#ffd59a"),
    ground: rgb("#17191c"),
    pale: false,
  },
  {
    // Sunset at the horizon: the aggressive band. Apricot over orange over red into magenta.
    at: 0,
    stops: stops("#ffd9a8", "#ffab6b", "#f97857", "#e2524f", "#b83c5e", "#7c2f61"),
    backing: rgb("#ff9a66"),
    ground: rgb("#141015"),
    pale: false,
  },
  {
    // Civil dusk: red and rose falling into violet.
    at: -4,
    stops: stops("#e98a63", "#d05f5f", "#a9456a", "#7c3568", "#512a60", "#331f4b"),
    backing: rgb("#8a3f62"),
    ground: rgb("#0f0c16"),
    pale: true,
  },
  {
    // Blue hour: magenta into deep indigo.
    at: -9,
    stops: stops("#7a3a66", "#5a3064", "#43285e", "#312453", "#241f45", "#1b1a38"),
    backing: rgb("#3a285c"),
    ground: rgb("#0b0a14"),
    pale: true,
  },
  {
    // Astronomical: deep navy.
    at: -15,
    stops: stops("#2a2246", "#221e3e", "#1b1a34", "#15172b", "#101324", "#0c101e"),
    backing: rgb("#1b1a34"),
    ground: rgb("#07080f"),
    pale: true,
  },
  {
    // Night: near dark, a last warmth left in the deepest blue.
    at: -18,
    stops: stops("#17162b", "#131226", "#0f0f20", "#0c0d1b", "#090b16", "#070912"),
    backing: rgb("#0f0f20"),
    ground: rgb("#05060b"),
    pale: true,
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
  return {
    stops: s,
    backing: hex(mix(hi.backing, lo.backing, t)),
    ground: hex(mix(hi.ground, lo.ground, t)),
    // Turn the foreground pale once past the mid point of the civil-dusk step.
    pale: t < 0.5 ? hi.pale : lo.pale,
  };
}

/** Paints the sky for one sun elevation onto an element's colour variables (the document root by
 * default), which the body's gradient and backing read. Returns the sky it drew. */
export function applySky(elevation: number, root: HTMLElement = document.documentElement): Sky {
  const sky = skyAt(elevation);
  const vars = skyVars(sky);
  for (const name in vars) root.style.setProperty(name, vars[name]!);
  return sky;
}

/** The CSS the live sky sets on the carrier element, from a sky. The gradient keeps the angle the
 * static Sunrise used. */
export function skyVars(sky: Sky): Record<string, string> {
  const [a, b, c, d, e, f] = sky.stops;
  return {
    "--sun-light": a,
    "--sun-pale": b,
    "--sun-ivory": c,
    "--sun-apricot": d,
    "--sun-peach": e,
    "--sun-blush": f,
    "--sky-backing": sky.backing,
    "--art-ground": sky.ground,
  };
}
