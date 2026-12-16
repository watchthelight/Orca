// <wtl> project: orca | file: apps/desktop/src/lib/whohas.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import type { Participant, Track, WhoHas } from "./pod";
import { ASK_MOST, forget, marksOf, merge, refKey, wanted, type Known } from "./whohas";

const track = (id: string): Track => ({
  isrc: null,
  title: id,
  artists: ["Someone"],
  album: null,
  version: null,
  duration_ms: 180_000,
  explicit: null,
  year: null,
  refs: [{ provider: "spotify", id }],
});
const person = (id: Participant["id"], name: string): Participant => ({
  id,
  name,
  avatar: { hue: id * 40 },
  provider: "spotify",
  caps: [],
  presence: "here",
});
const state = (ids: string[], answers: WhoHas["answers"]): WhoHas => ({
  tracks: ids.map((id) => ({ provider: "spotify", id })),
  answers,
});

describe("who can play a track before it is queued", () => {
  it("names a track by its first id", () => {
    expect(refKey(track("a"))).toBe("spotify:a");
    expect(refKey({ refs: [] })).toBeNull();
  });

  it("takes answers in and keeps what a later question does not repeat", () => {
    let known: Known = {};
    known = merge(known, state(["a", "b"], [{ who: 0, found: ["matched", "unavailable"] }]));
    known = merge(known, state(["c"], [{ who: 1, found: ["alternative"] }]));
    expect(known).toEqual({ "spotify:a": { 0: "yes" }, "spotify:b": { 0: "no" }, "spotify:c": { 1: "other" } });
  });

  it("does not take 'not known' for an answer, and returns the same object when nothing came", () => {
    const known = merge({}, state(["a"], [{ who: 0, found: ["matched"] }]));
    expect(merge(known, state(["a"], [{ who: 0, found: ["pending"] }, { who: 1, found: ["pending"] }]))).toBe(known);
    expect(merge(known, null)).toBe(known);
    expect(merge(known, state(["a"], [{ who: 0, found: ["matched"] }]))).toBe(known);
  });

  it("asks about what is on show and not answered by everyone, ten at most", () => {
    const shown = Array.from({ length: 14 }, (_, at) => track(`t${at}`));
    const known: Known = { "spotify:t0": { 0: "yes", 1: "no" }, "spotify:t1": { 0: "yes" } };
    const next = wanted(shown, known, [0, 1], new Set(["spotify:t2"]));
    expect(next).toHaveLength(ASK_MOST);
    expect(next.map((one) => one.title).slice(0, 3)).toEqual(["t1", "t3", "t4"]);
    // Everyone answered everything on show: nothing to ask.
    expect(wanted([track("t0")], known, [0, 1], new Set())).toEqual([]);
    // A third person came: the same row is asked about again.
    expect(wanted([track("t0")], known, [0, 1, 2], new Set())).toHaveLength(1);
  });

  it("forgets what a seat answered when somebody else sits there", () => {
    const known: Known = { "spotify:a": { 0: "yes", 1: "no" } };
    expect(forget(known, 1)).toEqual({ "spotify:a": { 0: "yes" } });
  });

  it("marks everyone on a row, this side first, and says unknown where nobody answered", () => {
    const people = [person(0, "Kai"), person(1, "Sam"), person(2, "Noor")];
    const known: Known = { "spotify:a": { 0: "yes", 1: "no" } };
    const marks = marksOf(track("a"), known, people, 1, () => null);
    expect(marks.map((mark) => [mark.name, mark.has])).toEqual([
      ["Sam", "no"],
      ["Kai", "yes"],
      ["Noor", "unknown"],
    ]);
  });
});
