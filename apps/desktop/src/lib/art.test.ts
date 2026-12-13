// <wtl> project: orca | file: apps/desktop/src/lib/art.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { measure } from "./art";

/** A picture of `count` pixels, all of one color. */
function flat(count: number, r: number, g: number, b: number): Uint8ClampedArray {
  const pixels = new Uint8ClampedArray(count * 4);
  for (let at = 0; at < pixels.length; at += 4) pixels.set([r, g, b, 255], at);
  return pixels;
}

describe("measuring a cover for the backdrop", () => {
  it("darkens a light cover more than a dark one", () => {
    const light = measure(flat(576, 240, 230, 210));
    const dark = measure(flat(576, 30, 30, 40));
    expect(light.brightness).toBeLessThan(dark.brightness);
    expect(light.brightness).toBeGreaterThanOrEqual(0.3);
    expect(dark.brightness).toBeLessThanOrEqual(0.75);
  });

  it("follows the lightest parts, so one sun in a dark cover counts", () => {
    const night = flat(576, 20, 20, 30);
    const withSun = flat(576, 20, 20, 30);
    for (let cell = 0; cell < 30; cell += 1) withSun.set([255, 210, 120, 255], cell * 4);
    expect(measure(withSun).brightness).toBeLessThan(measure(night).brightness);
  });

  it("strengthens the colors of a muted cover and not of a vivid one", () => {
    const grey = measure(flat(576, 120, 120, 120));
    const vivid = measure(flat(576, 230, 40, 20));
    expect(grey.saturation).toBeGreaterThan(1);
    expect(vivid.saturation).toBeLessThan(1);
    expect(vivid.saturation).toBeGreaterThanOrEqual(0.85);
  });
});
