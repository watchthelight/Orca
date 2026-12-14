// <wtl> project: orca | file: apps/desktop/src/lib/queue.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import type { Place } from "./pod";
import {
  changeOf,
  indexOfPlace,
  movesToSay,
  neighbourOf,
  newsOf,
  replay,
  shown,
  type Held,
  type Intent,
} from "./queue";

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
    expect(changeOf(["a", "b"], ["x", "a", "b"])).toEqual({ added: ["x"], removed: [], moved: null, swapped: null, reordered: false });
    expect(changeOf(["a", "b", "c"], ["a", "c"])).toEqual({ added: [], removed: ["b"], moved: null, swapped: null, reordered: false });
  });

  it("names the one row that was carried somewhere else, up or down", () => {
    expect(changeOf(["a", "b", "c", "d"], ["a", "d", "b", "c"]).moved).toBe("d");
    expect(changeOf(["a", "b", "c", "d"], ["b", "c", "d", "a"]).moved).toBe("a");
  });

  it("names both rows of an adjacent swap, and neither as the one that was carried", () => {
    // Carrying b down one place and carrying c up one place give the same two orders, so the
    // orders cannot say which it was.
    const change = changeOf(["a", "b", "c", "d"], ["a", "c", "b", "d"]);
    expect(change.moved).toBeNull();
    expect(change.swapped).toEqual(["c", "b"]);
    expect(change.reordered).toBe(false);
    // At the ends of the list too.
    expect(changeOf(["a", "b"], ["b", "a"]).swapped).toEqual(["b", "a"]);
    // A row carried two places is not a swap: only one row explains it.
    expect(changeOf(["a", "b", "c"], ["b", "c", "a"]).swapped).toBeNull();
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
    expect(changeOf(["a", "b"], ["a", "b"])).toEqual({ added: [], removed: [], moved: null, swapped: null, reordered: false });
  });
});

describe("when this side's move of a row is said", () => {
  const move = (key: number, answered: boolean): Intent => ({
    key,
    kind: "move",
    item: "r",
    place: { at: "next" },
    answered,
  });

  it("waits while a change of this side for that row is unanswered", () => {
    const unsaid = [{ item: "r", accepted: true }];
    expect(movesToSay(unsaid, [move(2, false)], ["a", "b", "r", "c"])).toEqual({ say: [], keep: unsaid });
  });

  it("says the place the host's list gives the row, not the one asked for last", () => {
    // The row stood fourth. Two moves were asked for, to third and to second. The host took
    // the first and refused the second, so the row is third, and third is what is said.
    const host = ["a", "b", "r", "c"];
    const afterFirstAnswer = movesToSay([{ item: "r", accepted: true }], [move(2, false)], host);
    expect(afterFirstAnswer.say).toEqual([]);
    const afterRefusal = movesToSay(afterFirstAnswer.keep, [], host);
    expect(afterRefusal).toEqual({ say: [{ item: "r", at: 2 }], keep: [] });
  });

  it("waits for an agreed move to show in the host's list", () => {
    const unsaid = [{ item: "r", accepted: true }];
    expect(movesToSay(unsaid, [move(1, true)], ["a", "b", "c", "r"]).say).toEqual([]);
  });

  it("says nothing for a row whose every move was refused", () => {
    expect(movesToSay([{ item: "r", accepted: false }], [], ["a", "b", "c", "r"])).toEqual({ say: [], keep: [] });
  });

  it("says nothing for a row that is gone", () => {
    expect(movesToSay([{ item: "r", accepted: true }], [], ["a", "b", "c"])).toEqual({ say: [], keep: [] });
  });

  it("says each row once", () => {
    const first = movesToSay([{ item: "r", accepted: true }], [], ["r", "a"]);
    expect(first.say).toEqual([{ item: "r", at: 0 }]);
    expect(movesToSay(first.keep, [], ["r", "a"]).say).toEqual([]);
  });
});

describe("what changed in the host's queue, as news about the others", () => {
  /** A queue with `played` behind the mark, `current` at it and `upcoming` ahead. */
  const held = (upcoming: string[], current: string | null = "now", played: string[] = []): Held => ({
    upcoming,
    known: new Set([...played, ...(current === null ? [] : [current]), ...upcoming]),
  });
  const nobody = new Set<string>();

  it("names a row that is new to the queue", () => {
    expect(newsOf(held(["a", "b"]), held(["a", "x", "b"]), nobody)).toMatchObject({
      added: ["x"],
      removed: [],
      moved: null,
      swapped: null,
      reordered: false,
    });
  });

  it("does not call a track added when it comes back from what was played", () => {
    // Previous: the playing track goes back to the front of what comes next.
    const before = held(["b", "c"], "a", ["z"]);
    const after = held(["a", "b", "c"], "z", []);
    expect(newsOf(before, after, nobody)).toMatchObject({ added: [], removed: [], reordered: false });
    // Repeat of the whole queue: what was played is queued again.
    const wrapped = newsOf(held([], "c", ["a", "b"]), held(["b", "c"], "a", []), nobody);
    expect(wrapped.added).toEqual([]);
  });

  it("does not call a track removed when its turn came or it was skipped past", () => {
    expect(newsOf(held(["b", "c", "d"], "a"), held(["c", "d"], "b", ["a"]), nobody).removed).toEqual([]);
    expect(newsOf(held(["b", "c", "d"], "a"), held(["d"], "c", ["a", "b"]), nobody).removed).toEqual([]);
  });

  it("names a row that left the queue altogether", () => {
    expect(newsOf(held(["a", "b", "c"]), held(["a", "c"]), nobody).removed).toEqual(["b"]);
  });

  it("leaves out what this side did itself", () => {
    const mine = new Set(["b"]);
    expect(newsOf(held(["a", "b", "c"]), held(["a", "c"]), mine).removed).toEqual([]);
    expect(newsOf(held(["a", "b", "c", "d"]), held(["b", "a", "c", "d"]), mine)).toMatchObject({
      moved: null,
      swapped: null,
      reordered: false,
    });
  });

  it("still tells what another listener moved in the same view as a move of this side", () => {
    // This side carried b to the front. In the same view somebody carried e to the front of
    // the rest. Without b the others' rows read c d e -> e c d: one row moved.
    const news = newsOf(held(["a", "b", "c", "d", "e"]), held(["b", "a", "e", "c", "d"]), new Set(["b"]));
    expect(news.moved).toBe("e");
    expect(news.reordered).toBe(false);
  });

  it("calls two moves in one view a changed order, since no single row explains it", () => {
    const news = newsOf(held(["a", "b", "c", "d", "e"]), held(["b", "a", "c", "e", "d"]), nobody);
    expect(news).toMatchObject({ moved: null, swapped: null, reordered: true });
  });
});
