// <wtl> project: orca | file: apps/desktop/src/lib/sky.test.ts | author: watchthelight </wtl>
// The sky ramp: day stays light with a dark foreground, night turns dark with a pale one, and the
// mix between anchors never leaves the range.

import { describe, expect, it } from "vitest";

import { skyAt, skyVars } from "./sky";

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

  it("names the window's colour variables", () => {
    const vars = skyVars(skyAt(0));
    expect(vars["--sun-light"]).toMatch(/^#[0-9a-f]{6}$/);
    expect(vars["--sky-backing"]).toMatch(/^#[0-9a-f]{6}$/);
  });
});
