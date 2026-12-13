// <wtl> project: orca | file: apps/desktop/src/lib/tone.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { CROSS_MS, IN_MS, OUT_MS, SETTLED_MS, toneSteps } from "./tone";

describe("a change of tone", () => {
  it("hides the foreground before the ground moves and shows it once the ground is still", () => {
    const steps = toneSteps(false);
    const out = steps.find((step) => step.phase === "out");
    const cross = steps.find((step) => step.switches);
    const shown = steps.find((step) => step.phase === "shown");
    if (out === undefined || cross === undefined || shown === undefined) throw new Error("steps");
    expect(out.at).toBe(0);
    // The switch comes when the fade out has ended, never during it.
    expect(cross.at).toBeGreaterThanOrEqual(out.at + OUT_MS);
    expect(cross.phase).toBe("crossing");
    // Full strength again only once the backdrop has finished its crossing.
    expect(shown.at).toBeGreaterThanOrEqual(cross.at + CROSS_MS);
    expect(SETTLED_MS).toBe(shown.at);
  });

  it("stays within the time the Windows motion guidance gives a large change", () => {
    // Out, cross and in together: under a second.
    expect(OUT_MS + CROSS_MS + IN_MS).toBeLessThan(1000);
  });

  it("is one cut under reduced motion", () => {
    expect(toneSteps(true)).toEqual([{ at: 0, phase: "shown", switches: true }]);
  });
});
