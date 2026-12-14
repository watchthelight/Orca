// <wtl> project: orca | file: apps/desktop/src/lib/stars.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { STAR_RISE, STARS, starsOf } from "./stars";

describe("the stars", () => {
  it("are the same stars every time", () => {
    expect(starsOf(150, 1212)).toEqual(STARS);
    expect(starsOf(150, 1213)).not.toEqual(STARS);
  });

  it("lie inside the window, each small", () => {
    expect(STARS).toHaveLength(150);
    for (const star of STARS) {
      expect(star.x).toBeGreaterThanOrEqual(0);
      expect(star.x).toBeLessThanOrEqual(100);
      expect(star.y).toBeGreaterThanOrEqual(0);
      expect(star.y).toBeLessThanOrEqual(100);
      expect(star.r).toBeGreaterThanOrEqual(0.45);
      expect(star.r).toBeLessThanOrEqual(1.3);
      expect(star.peak).toBeGreaterThan(0);
      expect(star.peak).toBeLessThanOrEqual(1);
    }
  });

  it("are all out when the sky says so, and none before it says anything", () => {
    for (const star of STARS) {
      expect(star.from).toBeGreaterThanOrEqual(0);
      expect(star.from + STAR_RISE).toBeLessThanOrEqual(1);
    }
  });

  it("come out the bright ones first", () => {
    const bright = STARS.filter((star) => star.peak > 0.8);
    const faint = STARS.filter((star) => star.peak < 0.45);
    const mean = (stars: typeof bright): number => stars.reduce((sum, star) => sum + star.from, 0) / stars.length;
    expect(bright.length).toBeGreaterThan(0);
    expect(faint.length).toBeGreaterThan(bright.length);
    expect(mean(bright)).toBeLessThan(mean(faint));
  });
});
