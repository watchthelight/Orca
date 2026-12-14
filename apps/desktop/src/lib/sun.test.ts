// <wtl> project: orca | file: apps/desktop/src/lib/sun.test.ts | author: watchthelight </wtl>
// The sun's elevation against places and moments whose answer is known, so the solar maths cannot
// drift. Tolerances are loose: the sky needs a degree or two, not an arc-minute.

import { describe, expect, it } from "vitest";

import { sunPosition } from "./sun";

describe("sun position", () => {
  it("is high over Greenwich at noon on the June solstice", () => {
    // Greenwich (51.48 N, 0 E), near solar noon. Elevation is about 90 - (lat - declination),
    // declination about 23.4 at the solstice: roughly 62 degrees.
    const { elevation } = sunPosition(new Date("2026-06-21T12:00:00Z"), 51.48, 0);
    expect(elevation).toBeGreaterThan(59);
    expect(elevation).toBeLessThan(65);
  });

  it("is nearly overhead at the equator at noon on an equinox", () => {
    const { elevation } = sunPosition(new Date("2026-03-20T12:00:00Z"), 0, 0);
    expect(elevation).toBeGreaterThan(85);
  });

  it("is below the horizon at the equator at midnight", () => {
    const { elevation } = sunPosition(new Date("2026-03-20T00:00:00Z"), 0, 0);
    expect(elevation).toBeLessThan(-80);
  });

  it("reads the instant off UTC, so the longitude moves noon, not the clock", () => {
    // 90 degrees west, the sun is near its highest six hours after Greenwich noon.
    const { elevation } = sunPosition(new Date("2026-03-20T18:00:00Z"), 0, -90);
    expect(elevation).toBeGreaterThan(85);
  });
});
