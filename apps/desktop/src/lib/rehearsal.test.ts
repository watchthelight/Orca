// <wtl> project: orca | file: apps/desktop/src/lib/rehearsal.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { sweep } from "./rehearsal";

describe("a sweep", () => {
  it("has both ends and even steps between them", () => {
    expect(sweep(0, 1, 4)).toEqual([0, 0.25, 0.5, 0.75, 1]);
    expect(sweep(1, 0, 2)).toEqual([1, 0.5, 0]);
  });

  it("is never less than its two ends", () => {
    expect(sweep(0, 1, 0)).toEqual([0, 1]);
  });
});
