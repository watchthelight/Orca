// <wtl> project: orca | file: apps/desktop/src/lib/sky.test.ts | author: watchthelight </wtl>
// The sky ramp: day stays light with a dark foreground, night turns dark with a pale one, and the
// mix between anchors never leaves the range. The day is blue, the low sun is Orca's own Sunrise,
// the stars wait for the dark, and the light is on the side the sun is on.

import { describe, expect, it } from "vitest";

import { msOf, skyAt, skyVars, SUNRISE_ELEVATION } from "./sky";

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
