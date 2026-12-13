// <wtl> project: orca | file: apps/desktop/src/lib/tone.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { BACKING, CROSS_MS, IN_MS, SETTLED_MS, toneSteps } from "./tone";

/** Relative luminance of an sRGB color, 0 to 255 each. */
function luminance([r, g, b]: number[]): number {
  const lin = (c: number): number => {
    const s = c / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(r ?? 0) + 0.7152 * lin(g ?? 0) + 0.0722 * lin(b ?? 0);
}

function contrast(a: number[], b: number[]): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return ((hi ?? 0) + 0.05) / ((lo ?? 0) + 0.05);
}

/** The backing over the worst backdrop: `ground` at BACKING over `under`. */
function over(ground: number[], under: number[]): number[] {
  return ground.map((c, at) => c * BACKING + (under[at] ?? 0) * (1 - BACKING));
}

describe("a change of tone", () => {
  it("never hides the foreground: text and backing switch together at the start", () => {
    const steps = toneSteps(false);
    expect(steps[0]).toEqual({ at: 0, phase: "backed", switches: true });
    expect(steps.every((step) => step.phase === "backed" || step.phase === "shown")).toBe(true);
    // The backing goes only once the backdrop has finished its crossing.
    const shown = steps.find((step) => step.phase === "shown");
    expect(shown?.at).toBe(CROSS_MS);
    expect(SETTLED_MS).toBe(CROSS_MS);
  });

  it("keeps the text legible on the backing over any backdrop", () => {
    const pale = [247, 242, 233];
    const brown = [73, 55, 45];
    const artGround = [23, 27, 30];
    const sunPale = [255, 247, 217];
    // Pale text on the dark backing over white, brown text on the light backing over black.
    expect(contrast(pale, over(artGround, [255, 255, 255]))).toBeGreaterThan(4.5);
    expect(contrast(brown, over(sunPale, [0, 0, 0]))).toBeGreaterThan(4.5);
  });

  it("stays within the time the Windows motion guidance gives a large change", () => {
    expect(CROSS_MS + IN_MS).toBeLessThan(1000);
  });

  it("is one cut under reduced motion", () => {
    expect(toneSteps(true)).toEqual([{ at: 0, phase: "shown", switches: true }]);
  });
});