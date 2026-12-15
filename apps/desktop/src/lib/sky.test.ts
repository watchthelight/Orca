// <wtl> project: orca | file: apps/desktop/src/lib/sky.test.ts | author: watchthelight </wtl>
// The sky ramp: day stays light with a dark foreground, night turns dark with a pale one, and the
// mix between anchors never leaves the range. The day is blue, the low sun is Orca's own Sunrise,
// the stars wait for the dark, and the light is on the side the sun is on. At every elevation the
// foreground the sky asks for reads on every colour of it.

import { describe, expect, it } from "vitest";

import tokens from "../styles/tokens.css?raw";
import {
  colourOf,
  contrastOn,
  firmOf,
  holdOf,
  INKS,
  mixInk,
  mixSky,
  msOf,
  skyAt,
  skyVars,
  SUNRISE_ELEVATION,
  TEXT_CONTRAST,
  TURN,
  type Ink,
} from "./sky";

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

/** A tint as tokens.css writes it, `rgb(r g b / calc(a * var(--tint-hold)))`, at full strength. */
function tintIn(rule: string, name: string): string {
  const found = /^rgb\((\d+ \d+ \d+) \/ calc\(([\d.]+) \* var\(--tint-hold\)\)\)$/.exec(tokenIn(rule, name));
  if (found === null) throw new Error(`${rule} ${name} is not a tint held by --tint-hold`);
  return `rgb(${found[1]} / ${found[2]})`;
}

const solid = (text: string): [number, number, number] => colourOf(text).slice(0, 3) as [number, number, number];

/** One colour laid over a solid one. */
function laid(tint: string, part: number, ground: string): [number, number, number] {
  const [r, g, b, a] = colourOf(tint);
  const under = solid(ground);
  const strength = a * part;
  return [r, g, b].map((c, i) => c * strength + under[i]! * (1 - strength)) as [number, number, number];
}

/** Every elevation from straight overhead to the middle of the night, a tenth of a degree apart,
 * and close to the turn on both sides of it. */
function everyElevation(): number[] {
  const all: number[] = [TURN + 0.001, TURN - 0.001];
  for (let tenth = 900; tenth >= -900; tenth -= 1) all.push(tenth / 10);
  return all;
}

describe("the foreground on the sky", () => {
  it("is the same in the style sheet as in the arithmetic", () => {
    for (const ink of ["warm", "blue", "pale"] as const) {
      expect(tokenIn(RULE[ink], "--fg")).toBe(INKS[ink].fg);
      expect(tokenIn(RULE[ink], "--fg-soft-drawn")).toBe(INKS[ink].soft);
      expect(tintIn(RULE[ink], "--wash")).toBe(INKS[ink].wash);
      expect(tintIn(RULE[ink], "--wash-strong")).toBe(INKS[ink].washStrong);
    }
    // The soft foreground is worn as a mix of the two, as `mixInk` mixes them.
    expect(tokenIn(":root", "--fg-soft")).toBe(
      "color-mix(in srgb, var(--fg) var(--soft-firm), var(--fg-soft-drawn))",
    );
    // Without the live sky the window wears the static Sunrise, with its numbers.
    const sunrise = skyAt(SUNRISE_ELEVATION);
    expect(tokenIn(":root", "--soft-firm")).toBe(`${firmOf(sunrise)}%`);
    expect(tokenIn(":root", "--tint-hold")).toBe(String(holdOf(sunrise)));
    expect(skyVars(sunrise)["--soft-firm"]).toBe(`${firmOf(sunrise)}%`);
    expect(skyVars(sunrise)["--tint-hold"]).toBe(String(holdOf(sunrise)));
  });

  // Text stands on every part of the window, so both foregrounds have to read on all six
  // colours and on the flat colour of the compact window: 4.5 to 1, what WCAG asks of text.
  // The soft one carries 12 px text (times, states, the version). Until 2.2.0 it was held at
  // 3.2 only, and a time on the row that plays stood at 2.9 at sunset (the design review of
  // 2026-12-15, finding 03). Now it goes toward the strong one as far as the sky asks, and the
  // row tints step back where they would take the strong one under the mark.
  it("reads on every colour of the sky at every elevation, on a tinted row too", () => {
    const least = { fg: Infinity, soft: Infinity, softHover: Infinity, fgPlaying: Infinity };
    for (const elevation of everyElevation()) {
      const sky = skyAt(elevation);
      const ink = INKS[sky.ink];
      const hold = holdOf(sky);
      const soft = mixInk(colourOf(ink.fg), colourOf(ink.soft), firmOf(sky) / 100);
      for (const ground of [...sky.stops, sky.backing]) {
        const now = {
          fg: contrastOn(colourOf(ink.fg), solid(ground)),
          soft: contrastOn(soft, solid(ground)),
          // A row under the pointer, and the row that plays, whose time is in the strong one.
          softHover: contrastOn(soft, laid(ink.wash, hold, ground)),
          fgPlaying: contrastOn(colourOf(ink.fg), laid(ink.washStrong, hold, ground)),
        };
        for (const name of Object.keys(now) as (keyof typeof now)[]) {
          if (now[name] < TEXT_CONTRAST) {
            throw new Error(`at ${elevation} degrees on ${ground}: ${name} is ${now[name].toFixed(2)} to 1`);
          }
          least[name] = Math.min(least[name], now[name]);
        }
      }
    }
    for (const value of Object.values(least)) expect(value).toBeGreaterThanOrEqual(TEXT_CONTRAST);
  });

  it("leaves the soft foreground as drawn where the sky lets it, and the tints whole by day and night", () => {
    expect(firmOf(skyAt(-18))).toBe(0);
    expect(firmOf(skyAt(-40))).toBe(0);
    for (const elevation of [90, 50, 24, 12, SUNRISE_ELEVATION, 3, TURN + 0.001, -9, -18]) {
      expect(holdOf(skyAt(elevation))).toBe(1);
    }
    // Right under the horizon the afterglow is as light as a sky gets under the pale
    // foreground: there the tint all but goes, for the minutes it lasts.
    expect(holdOf(skyAt(TURN - 0.001))).toBeLessThan(0.5);
    expect(holdOf(skyAt(TURN - 0.001))).toBeGreaterThan(0);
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
      const stops = skyAt(elevation).stops.map((stop) => contrastOn([0, 0, 0, 1], solid(stop)));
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
