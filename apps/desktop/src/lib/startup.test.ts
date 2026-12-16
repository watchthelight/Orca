// <wtl> project: orca | file: apps/desktop/src/lib/startup.test.ts | author: watchthelight </wtl>
// The fixture files are also read by the Rust tests in crates/app/src/startup.rs, which hold the
// shell's own serialization to them. The times in them are test inputs, not measurements.
import { describe, expect, it } from "vitest";
import failed from "../../fixtures/startup-failed.json";
import finished from "../../fixtures/startup-finished.json";
import loading from "../../fixtures/startup-loading.json";
import stalled from "../../fixtures/startup-stalled.json";
import { fraction, newer, parseSnapshot, timeline, type Snapshot } from "./startup";

function must(value: unknown): Snapshot {
  const snapshot = parseSnapshot(value);
  if (snapshot === null) throw new Error("the fixture was not accepted");
  return snapshot;
}

describe("parseSnapshot", () => {
  it("accepts what the shell sends, unchanged", () => {
    for (const fixture of [loading, stalled, failed, finished]) {
      expect(parseSnapshot(fixture)).toEqual(fixture);
    }
  });

  it("refuses anything that is not a report", () => {
    for (const value of [null, undefined, 7, "loading", [], [loading]]) {
      expect(parseSnapshot(value)).toBeNull();
    }
  });

  it("refuses a report with a field missing", () => {
    for (const field of Object.keys(loading)) {
      const copy: Record<string, unknown> = { ...loading };
      delete copy[field];
      expect(parseSnapshot(copy), `without ${field}`).toBeNull();
    }
  });

  it("refuses counts that are not whole and non-negative", () => {
    for (const bad of [-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, "2", null]) {
      expect(parseSnapshot({ ...loading, revision: bad }), `revision ${String(bad)}`).toBeNull();
      expect(parseSnapshot({ ...loading, completed: bad }), `completed ${String(bad)}`).toBeNull();
      expect(parseSnapshot({ ...loading, total: bad }), `total ${String(bad)}`).toBeNull();
    }
    expect(parseSnapshot({ ...loading, splash_painted_ms: -4 })).toBeNull();
    expect(parseSnapshot({ ...loading, revealed_ms: 0.5 })).toBeNull();
  });

  it("refuses a count that disagrees with the stage list", () => {
    expect(parseSnapshot({ ...loading, completed: 3 })).toBeNull();
    expect(parseSnapshot({ ...loading, completed: 5 })).toBeNull();
    expect(parseSnapshot({ ...loading, total: 6 })).toBeNull();
    expect(parseSnapshot({ ...loading, stages: loading.stages.slice(1) })).toBeNull();
  });

  it("refuses a malformed stage or stall", () => {
    const [first, ...rest] = loading.stages;
    expect(parseSnapshot({ ...loading, stages: [{ ...first, id: 1 }, ...rest] })).toBeNull();
    expect(parseSnapshot({ ...loading, stages: [{ ...first, done_ms: "40" }, ...rest] })).toBeNull();
    expect(parseSnapshot({ ...loading, stages: ["shell", ...rest] })).toBeNull();
    expect(parseSnapshot({ ...stalled, stalled: true })).toBeNull();
    expect(parseSnapshot({ ...stalled, stalled: { stage: "interface" } })).toBeNull();
    expect(parseSnapshot({ ...stalled, stalled: { stage: 4, after_ms: 10000 } })).toBeNull();
  });

  it("refuses a malformed failure", () => {
    const bad = [
      true,
      7,
      "open_main",
      {},
      ["open_main", "test input"],
      { step: "open_main" },
      { detail: "test input" },
      { step: 1, detail: "test input" },
      { step: "open_main", detail: null },
    ];
    for (const value of bad) {
      expect(parseSnapshot({ ...failed, failed: value }), JSON.stringify(value)).toBeNull();
    }
  });
});

describe("newer", () => {
  const early = must(loading);
  const late = must(finished);

  it("takes the first report", () => {
    expect(newer(null, early)).toBe(early);
  });

  it("moves forward", () => {
    expect(newer(early, late)).toBe(late);
  });

  it("never moves back when reports arrive out of order", () => {
    expect(newer(late, early)).toBe(late);
  });

  it("keeps what it has on a repeat", () => {
    expect(newer(early, { ...early })).toBe(early);
  });
});

describe("timeline", () => {
  it("puts everything in the order it happened", () => {
    expect(timeline(must(finished))).toEqual([
      { what: { stage: "shell" }, at_ms: 40 },
      { what: "splash_painted", at_ms: 180 },
      { what: { stage: "request" }, at_ms: 220 },
      { what: { stage: "sky" }, at_ms: 330 },
      { what: { stage: "page" }, at_ms: 400 },
      { what: { stage: "interface" }, at_ms: 430 },
      { what: "revealed", at_ms: 781 },
    ]);
  });

  it("lists what has not happened last, in the shell's order", () => {
    expect(timeline(must(loading))).toEqual([
      { what: { stage: "shell" }, at_ms: 40 },
      { what: "splash_painted", at_ms: 180 },
      { what: { stage: "request" }, at_ms: 220 },
      { what: { stage: "page" }, at_ms: null },
      { what: { stage: "interface" }, at_ms: null },
      { what: { stage: "sky" }, at_ms: null },
      { what: "revealed", at_ms: null },
    ]);
  });

  it("keeps the shell's order for things that share a time", () => {
    const report = must(finished);
    const tied = {
      ...report,
      stages: report.stages.map((stage) => ({ ...stage, done_ms: 300 })),
      splash_painted_ms: 300,
    };
    expect(timeline(tied).map((moment) => moment.what)).toEqual([
      { stage: "shell" },
      { stage: "request" },
      { stage: "page" },
      { stage: "interface" },
      { stage: "sky" },
      "splash_painted",
      "revealed",
    ]);
  });

  it("lists a loading window that never drew as not having happened", () => {
    const silent = { ...must(finished), splash_painted_ms: null };
    expect(timeline(silent).at(-1)).toEqual({ what: "splash_painted", at_ms: null });
  });
});

describe("fraction", () => {
  it("is nothing before the first report", () => {
    expect(fraction(null)).toBe(0);
  });

  it("is the share of stages done", () => {
    expect(fraction(must(loading))).toBe(0.4);
    expect(fraction(must(stalled))).toBe(0.6);
    expect(fraction(must(finished))).toBe(1);
  });

  it("is nothing when there are no stages", () => {
    expect(fraction({ ...must(loading), completed: 0, total: 0, stages: [] })).toBe(0);
  });
});
