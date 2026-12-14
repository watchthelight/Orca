// <wtl> project: orca | file: apps/desktop/src/lib/queue.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import type { Place } from "./pod";
import { changeOf, indexOfPlace, neighbourOf, replay, shown, type Intent } from "./queue";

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

const rows = (...ids: string[]): { id: string }[] => ids.map((id) => ({ id }));
const order = (list: readonly { id: string }[]): string => list.map((row) => row.id).join("");

describe("a place among the rows", () => {
  it("is found by its neighbours, as the host finds it", () => {
    expect(indexOfPlace(["a", "b", "c"], { at: "next" })).toBe(0);
    expect(indexOfPlace(["a", "b", "c"], { at: "end" })).toBe(3);
    expect(indexOfPlace(["a", "b", "c"], { at: "after", item: "b" })).toBe(2);
    expect(indexOfPlace(["a", "b", "c"], { at: "before", item: "b" })).toBe(1);
    expect(indexOfPlace(["a", "b", "c"], { at: "between", after: "a", before: "b" })).toBe(1);
  });

  it("holds when one of the two neighbours of a drop is gone", () => {
    expect(indexOfPlace(["b", "c"], { at: "between", after: "a", before: "b" })).toBe(0);
    expect(indexOfPlace(["a", "c"], { at: "between", after: "a", before: "b" })).toBe(1);
  });

  it("is nowhere when every row it names is gone", () => {
    expect(indexOfPlace(["c"], { at: "between", after: "a", before: "b" })).toBeNull();
    expect(indexOfPlace(["c"], { at: "after", item: "a" })).toBeNull();
  });
});

describe("the host's list with this side's unanswered changes on top", () => {
  const move = (key: number, item: string, place: Place): Intent => ({
    key,
    kind: "move",
    item,
    place,
    answered: false,
  });

  it("is the host's list itself when nothing was asked", () => {
    const host = rows("a", "b", "c");
    expect(replay(host, [])).toBe(host);
  });

  it("shows a move before the host has answered", () => {
    const shownNow = replay(rows("a", "b", "c", "d"), [move(1, "d", { at: "between", after: "a", before: "b" })]);
    expect(order(shownNow)).toBe("adbc");
  });

  it("keeps the move in place when somebody else adds a row above meanwhile", () => {
    const intents = [move(1, "d", { at: "between", after: "a", before: "b" })];
    // The other listener's track x arrives first in the host's list. The move still stands
    // between a and b, by their ids.
    expect(order(replay(rows("x", "a", "b", "c", "d"), intents))).toBe("xadbc");
  });

  it("tells two rows of the same track apart, since a row is its id", () => {
    const twins = [
      { id: "one", title: "Same song" },
      { id: "two", title: "Same song" },
      { id: "z", title: "Other" },
    ];
    const shownNow = replay(twins, [move(1, "two", { at: "end" })]);
    expect(order(shownNow)).toBe("oneztwo");
  });

  it("carries moves out in the order they were asked for", () => {
    const intents = [
      move(1, "d", { at: "between", after: "a", before: "b" }),
      move(2, "d", { at: "next" }),
    ];
    expect(order(replay(rows("a", "b", "c", "d"), intents))).toBe("dabc");
  });

  it("leaves a row where the host has it when the row or its place is gone", () => {
    const intents = [move(1, "d", { at: "between", after: "a", before: "b" })];
    expect(order(replay(rows("a", "b", "c"), intents))).toBe("abc");
    expect(order(replay(rows("c", "d"), intents))).toBe("cd");
  });

  it("keeps a row that waits to be removed until the host has removed it", () => {
    const intents: Intent[] = [{ key: 1, kind: "remove", item: "b", answered: false }];
    expect(order(replay(rows("a", "b", "c"), intents))).toBe("abc");
  });
});

describe("whether the host's list shows what was asked", () => {
  const moved: Intent = {
    key: 1,
    kind: "move",
    item: "d",
    place: { at: "between", after: "a", before: "b" },
    answered: true,
  };

  it("is so once the row stands in its place", () => {
    expect(shown(["a", "b", "c", "d"], moved)).toBe(false);
    expect(shown(["a", "d", "b", "c"], moved)).toBe(true);
    expect(shown(["x", "a", "d", "b", "c"], moved)).toBe(true);
  });

  it("is so when the row is gone, for a move and for a removal", () => {
    expect(shown(["a", "b"], moved)).toBe(true);
    expect(shown(["a"], { key: 2, kind: "remove", item: "b", answered: true })).toBe(true);
    expect(shown(["a", "b"], { key: 2, kind: "remove", item: "b", answered: true })).toBe(false);
  });
});

describe("what changed between two orders of the list", () => {
  it("names rows that came and rows that went", () => {
    expect(changeOf(["a", "b"], ["x", "a", "b"])).toEqual({ added: ["x"], removed: [], moved: null, reordered: false });
    expect(changeOf(["a", "b", "c"], ["a", "c"])).toEqual({ added: [], removed: ["b"], moved: null, reordered: false });
  });

  it("names the one row that was carried somewhere else, up or down", () => {
    expect(changeOf(["a", "b", "c", "d"], ["a", "d", "b", "c"]).moved).toBe("d");
    expect(changeOf(["a", "b", "c", "d"], ["b", "c", "d", "a"]).moved).toBe("a");
    expect(changeOf(["a", "b", "c", "d"], ["a", "c", "b", "d"]).moved).not.toBeNull();
  });

  it("still names it when another row was added in the same step", () => {
    const change = changeOf(["a", "b", "c"], ["x", "c", "a", "b"]);
    expect(change.added).toEqual(["x"]);
    expect(change.moved).toBe("c");
  });

  it("calls a shuffle a reorder and names no single row", () => {
    const change = changeOf(["a", "b", "c", "d"], ["d", "c", "b", "a"]);
    expect(change.moved).toBeNull();
    expect(change.reordered).toBe(true);
  });

  it("finds nothing when the order is the same", () => {
    expect(changeOf(["a", "b"], ["a", "b"])).toEqual({ added: [], removed: [], moved: null, reordered: false });
  });
});
