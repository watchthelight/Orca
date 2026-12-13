// <wtl> project: orca | file: apps/desktop/src/lib/drag.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { landing, makeRoom } from "./drag";

/** The order the rows are drawn in during a drag, the carried row at its landing place. */
function drawn(count: number, from: number, to: number): number[] {
  const height = 10;
  const tops = Array.from({ length: count }, (_, index) =>
    index === from ? landing(from, to) * height : index * height + makeRoom(index, from, to, height),
  );
  return tops.map((top, index) => ({ top, index })).sort((a, b) => a.top - b.top).map((row) => row.index);
}

/** The order after the drop, as the queue makes it. */
function after(count: number, from: number, to: number): number[] {
  const order = Array.from({ length: count }, (_, index) => index).filter((index) => index !== from);
  order.splice(landing(from, to), 0, from);
  return order;
}

describe("a row carried through the queue", () => {
  it("lands in the gap it is let go over", () => {
    expect(landing(1, 4)).toBe(3);
    expect(landing(4, 1)).toBe(1);
    expect(landing(2, 2)).toBe(2);
    expect(landing(2, 3)).toBe(2);
  });

  it("shows, while it is held, exactly the order the drop will make", () => {
    for (let from = 0; from < 6; from += 1) {
      for (let to = 0; to <= 6; to += 1) {
        expect(drawn(6, from, to), `from ${from} to ${to}`).toEqual(after(6, from, to));
      }
    }
  });

  it("moves nothing when it is held over its own place", () => {
    for (let index = 0; index < 6; index += 1) {
      expect(makeRoom(index, 2, 2, 56)).toBe(0);
      expect(makeRoom(index, 2, 3, 56)).toBe(0);
    }
  });
});
