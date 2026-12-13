// <wtl> project: orca | file: apps/desktop/src/lib/queue.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { neighbourOf } from "./queue";

describe("the row that takes the focus after a remove", () => {
  it("is the next row, or the one before at the end", () => {
    expect(neighbourOf(["a", "b", "c"], 0)).toBe("b");
    expect(neighbourOf(["a", "b", "c"], 1)).toBe("c");
    expect(neighbourOf(["a", "b", "c"], 2)).toBe("b");
  });

  it("is none when the list empties or the place is not in it", () => {
    expect(neighbourOf(["a"], 0)).toBeNull();
    expect(neighbourOf(["a", "b"], 5)).toBeNull();
    expect(neighbourOf([], 0)).toBeNull();
  });
});
