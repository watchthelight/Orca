// <wtl> project: orca | file: apps/desktop/src/lib/sky.test.ts | author: watchthelight </wtl>
// The sky ramp: day stays light with a dark foreground, night turns dark with a pale one, and the
// mix between anchors never leaves the range. The day is blue, the low sun is Orca's own Sunrise,
// the stars wait for the dark, and the light is on the side the sun is on. At every elevation the
// foreground the sky asks for reads on every colour of it.

import { describe, expect, it } from "vitest";

import tokens from "../styles/tokens.css?raw";
import { mixSky, msOf, skyAt, skyVars, SUNRISE_ELEVATION, TURN, type Ink } from "./sky";

/** A rough lightness of a #rrggbb colour, 0 to 255. */
function lightness(hex: string): number {
  const n = Number.parseInt(hex.slice(1), 16);
  return ((n >> 16) + ((n >> 8) & 0xff) + (n & 0xff)) / 3;
}

describe("sky", () => {
  it("has six stops at every elevation", () => {
    for (const el of [60, 10, 0, -6, -12, -18, -30]) {
      expect(skyAt(el).stops).toHaveLength(6);
    }
  });

  it("keeps a dark foreground by day and a pale one at night", () => {
    expect(skyAt(50).pale).toBe(false);
    expect(skyAt(10).pale).toBe(false);
    expect(skyAt(-18).pale).toBe(true);
    expect(skyAt(-30).pale).toBe(true);
  });

  it("darkens from day to night", () => {
    const day = lightness(skyAt(50).stops[0]!);
    const dusk = lightness(skyAt(0).stops[0]!);
    const night = lightness(skyAt(-18).stops[0]!);
    expect(day).toBeGreaterThan(dusk);
    expect(dusk).toBeGreaterThan(night);
  });

  it("holds the brightest day and darkest night past the ends", () => {
    expect(skyAt(90).stops).toEqual(skyAt(60).stops);
    expect(skyAt(-90).stops).toEqual(skyAt(-18).stops);
  });

  it("is blue by day, with the cool dark foreground", () => {
    for (const el of [24, 35, 50, 90]) {
      const [r, g, b] = [1, 3, 5].map((i) => Number.parseInt(skyAt(el).backing.slice(i, i + 2), 16));
      expect(b).toBeGreaterThan(g!);
      expect(g).toBeGreaterThan(r!);
      expect(skyAt(el).ink).toBe("blue");
    }
    expect(skyAt(12).ink).toBe("warm");
    expect(skyAt(0).ink).toBe("warm");
    expect(skyAt(-9).ink).toBe("pale");
  });

  it("is the static Sunrise, colour for colour, where the dial rests the sun", () => {
    // The six colours of styles/tokens.css.
    expect(skyAt(SUNRISE_ELEVATION).stops).toEqual(["#fffbe9", "#fff7d9", "#fff1d2", "#ffe8bf", "#f8d4ac", "#f2c8ae"]);
    expect(skyAt(SUNRISE_ELEVATION).backing).toBe("#fff7d9");
    expect(skyAt(SUNRISE_ELEVATION).ink).toBe("warm");
  });

  it("brings the stars out only once the sky is all but black", () => {
    for (const el of [50, 0, -6, -12, -15.5]) expect(skyAt(el).stars).toBe(0);
    expect(skyAt(-18).stars).toBeGreaterThan(0);
    expect(skyAt(-18).stars).toBeLessThan(1);
    for (const el of [-21, -30, -90]) expect(skyAt(el).stars).toBe(1);
    // By the first star the lightest part of the sky is under a sixth of the way from black
    // to white.
    expect(lightness(skyAt(-15.5).stops[0]!)).toBeLessThan(40);
  });

  it("puts the light on the side the sun is on", () => {
    // Noon is at the top of the dial: the gradient runs from the top down.
    expect(skyVars(skyAt(50), 0)["--sky-angle"]).toBe("180.00deg");
    // Six in the evening is on the right: it runs from the right to the left.
    expect(skyVars(skyAt(0), 90)["--sky-angle"]).toBe("270.00deg");
    expect(skyVars(skyAt(-40), 180)["--sky-angle"]).toBe("0.00deg");
    // With no place for the sun the light keeps the side the static Sunrise has.
    expect(skyVars(skyAt(50))["--sky-angle"]).toBeUndefined();
  });

  it("names the window's colour variables", () => {
    const vars = skyVars(skyAt(0));
    expect(vars["--sun-light"]).toMatch(/^#[0-9a-f]{6}$/);
    expect(vars["--sky-backing"]).toMatch(/^#[0-9a-f]{6}$/);
  });
});

type Rgb = [number, number, number];

/** A colour as tokens.css writes it: `#rrggbb`, or `rgb(r g b / a)` with its strength. */
function colourOf(text: string): { rgb: Rgb; alpha: number } {
  const six = /^#([0-9a-f]{6})$/i.exec(text.trim());
  if (six !== null) {
    const n = Number.parseInt(six[1]!, 16);
    return { rgb: [(n >> 16) & 255, (n >> 8) & 255, n & 255], alpha: 1 };
  }
  const found = /^rgb\((\d+) (\d+) (\d+)(?: \/ ([\d.]+))?\)$/.exec(text.trim());
  if (found === null) throw new Error(`not a colour: ${text}`);
  return { rgb: [Number(found[1]), Number(found[2]), Number(found[3])], alpha: Number(found[4] ?? 1) };
}

/** The value a token has inside one rule of tokens.css. */
function tokenIn(rule: string, name: string): string {
  const from = tokens.indexOf(`${rule} {`);
  if (from < 0) throw new Error(`tokens.css has no rule ${rule}`);
  const body = tokens.slice(from, tokens.indexOf("\n}", from));
  const found = new RegExp(`\\n\\s*${name}:\\s*([^;]+);`).exec(body);
  if (found?.[1] === undefined) throw new Error(`${rule} has no ${name}`);
  return found[1];
}

/** The rule of tokens.css that holds the foreground each sky asks for (lib/livesky.ts). */
const RULE: Record<Ink, string> = { warm: ":root", blue: ':root[data-sky="blue"]', pale: ':root[data-sky="night"]' };

const channel = (c: number): number => {
  const s = c / 255;
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
const luminance = ([r, g, b]: Rgb): number => 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);

/** The contrast of a foreground token on a ground, by the WCAG formula. A foreground that is
 * not solid is laid over the ground first. */
function contrast(ink: Ink, token: string, ground: string): number {
  const fg = colourOf(tokenIn(RULE[ink], token));
  const bg = colourOf(ground).rgb;
  const laid = fg.rgb.map((c, i) => c * fg.alpha + bg[i]! * (1 - fg.alpha)) as Rgb;
  const a = luminance(laid);
  const b = luminance(bg);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

/** Every elevation from straight overhead to the middle of the night, a tenth of a degree apart,
 * and close to the turn on both sides of it. */
function everyElevation(): number[] {
  const all: number[] = [TURN + 0.001, TURN - 0.001];
  for (let tenth = 900; tenth >= -900; tenth -= 1) all.push(tenth / 10);
  return all;
}

describe("the foreground on the sky", () => {
  // Text stands on every part of the window, so the foreground has to read on all six colours
  // and on the flat colour of the compact window. 4.5 to 1 is what WCAG asks of text. The soft
  // foreground is held at 3.2, where it stood on the far end of the noon sky before the sky
  // turned at the horizon: no hour may be worse than noon.
  it("reads on every colour of the sky at every elevation", () => {
    let least = { fg: Infinity, soft: Infinity };
    for (const elevation of everyElevation()) {
      const sky = skyAt(elevation);
      for (const ground of [...sky.stops, sky.backing]) {
        const fg = contrast(sky.ink, "--fg", ground);
        const soft = contrast(sky.ink, "--fg-soft", ground);
        if (fg < 4.5 || soft < 3.2) {
          throw new Error(`at ${elevation} degrees on ${ground}: ${fg.toFixed(2)} and ${soft.toFixed(2)} to 1`);
        }
        least = { fg: Math.min(least.fg, fg), soft: Math.min(least.soft, soft) };
      }
    }
    expect(least.fg).toBeGreaterThanOrEqual(4.5);
    expect(least.soft).toBeGreaterThanOrEqual(3.2);
  });

  it("turns at the horizon, and mixes nothing across", () => {
    expect(skyAt(TURN).pale).toBe(false);
    expect(skyAt(TURN + 0.001).pale).toBe(false);
    expect(skyAt(TURN - 0.001).pale).toBe(true);
    // Hard orange to the far side with the sun on the horizon, the red of the afterglow under it.
    expect(skyAt(TURN).stops).toEqual(["#ffd9a8", "#ffc083", "#ffab6b", "#fea365", "#fd9e61", "#fc9b5f"]);
    expect(skyAt(TURN - 0.001).stops[0]).toBe("#b43a4e");
    // On each side of the turn the sky moves by little.
    expect(lightness(skyAt(TURN + 0.5).stops[5]!)).toBeGreaterThan(150);
    expect(lightness(skyAt(TURN - 0.5).stops[0]!)).toBeLessThan(110);
  });

  it("is darker the further the colour is from the sun, on both sides of the turn", () => {
    for (const elevation of [3, 1, TURN, -0.5, -2, -4, -9]) {
      const stops = skyAt(elevation).stops.map((stop) => luminance(colourOf(stop).rgb));
      for (let i = 1; i < stops.length; i += 1) expect(stops[i]).toBeLessThanOrEqual(stops[i - 1]!);
    }
  });
});

describe("a sky between two", () => {
  it("is the first at 0 and the second at 1, with the second's foreground all the way", () => {
    const light = skyAt(TURN);
    const dark = skyAt(TURN - 0.001);
    expect(mixSky(light, dark, 0).stops).toEqual(light.stops);
    expect(mixSky(light, dark, 1).stops).toEqual(dark.stops);
    expect(mixSky(light, dark, 1).backing).toBe(dark.backing);
    expect(mixSky(light, dark, 0.2).pale).toBe(true);
    expect(mixSky(light, dark, -1).stops).toEqual(light.stops);
    expect(mixSky(light, dark, 2).stops).toEqual(dark.stops);
  });

  it("passes between them colour for colour", () => {
    const half = mixSky(skyAt(TURN), skyAt(TURN - 0.001), 0.5);
    const middle = lightness(half.stops[0]!);
    expect(middle).toBeLessThan(lightness(skyAt(TURN).stops[0]!));
    expect(middle).toBeGreaterThan(lightness(skyAt(TURN - 0.001).stops[0]!));
  });
});

describe("a time out of a stylesheet", () => {
  it("is the same in either unit", () => {
    expect(msOf("2000ms")).toBe(2000);
    expect(msOf("2s")).toBe(2000);
    expect(msOf(" .15s ")).toBe(150);
  });

  it("is nothing where there is no time", () => {
    expect(msOf("")).toBe(0);
    expect(msOf("var(--t-sky)")).toBe(0);
  });
});
