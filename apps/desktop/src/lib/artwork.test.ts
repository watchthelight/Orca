// <wtl> project: orca | file: apps/desktop/src/lib/artwork.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { ART_FADE_MS, underFor } from "./artwork";

describe("the cover before a new one", () => {
  it("goes at once with reduced motion and soon after the fade otherwise", () => {
    expect(underFor(true)).toBe(0);
    expect(underFor(false)).toBeGreaterThan(ART_FADE_MS);
    expect(underFor(false)).toBeLessThan(ART_FADE_MS * 2);
  });
});
