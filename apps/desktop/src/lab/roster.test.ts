// <wtl> project: orca | file: apps/desktop/src/lab/roster.test.ts | author: watchthelight </wtl>
// The laboratory's Pod views grow to any roster from two to eight people (protocol minor 3,
// docs/decisions/0019-eight-person-pods.md). Every per-seat list in a fixture must have one entry
// for each of the eight seats, or the queue helpers read past the end of a three-seat list.
import { describe, expect, it } from "vitest";
import { type Item, mine, others, people, type Participant, type PodView, seat, theirs, SEATS } from "../lib/pod";

const files = import.meta.glob("../../fixtures/pod/*.json", { eager: true, import: "default" });
const names = ["Bash", "Kai", "Jules", "Noor", "Sam", "Rin", "Ash", "Ivy"];

function view(name: string): PodView {
  const found = files[`../../fixtures/pod/${name}.json`];
  if (found === undefined) throw new Error(`fixtures/pod has no ${name}.json`);
  return structuredClone(found) as PodView;
}

/** The host's view of a Pod of `size` people, grown the way the lab grows it. */
function grown(size: number): PodView {
  const base = view("playing");
  const first = base.guests[0];
  if (first === undefined) throw new Error("the playing view has a guest");
  const guests: Participant[] = [];
  for (let at = 1; at < size; at += 1) {
    guests.push({ ...structuredClone(first), id: at as Participant["id"], name: names[at] ?? `Guest ${at}` });
  }
  return { ...base, guests };
}

function items(of: PodView): Item[] {
  return [...(of.queue.current === null ? [] : [of.queue.current]), ...of.queue.upcoming, ...of.queue.history];
}

/** What a queue row asks of a view: Queue.svelte `second()` and `troubled()` over lib/pod helpers. */
function rowReads(of: PodView, item: Item): void {
  others(of)
    .filter((person) => item.availability[person.id].state === "unavailable")
    .map((person) => person.name);
  theirs(of, item.availability).some((their) => their.state === "unavailable");
  void mine(of, item.availability).state;
  void seat(of, item.added_by);
}

describe("per-seat fixtures carry one entry for every seat", () => {
  it("has eight seats", () => {
    expect(SEATS).toBe(8);
  });

  for (const name of ["playing", "paused", "away", "playing-guest", "away-guest", "over-ended", "over-left"]) {
    it(`${name}: every list per seat has eight entries`, () => {
      const of = view(name);
      for (const item of items(of)) expect(item.availability, `${name} ${item.id}`).toHaveLength(SEATS);
      expect(of.playback.readiness).toHaveLength(SEATS);
    });
  }

  for (let size = 2; size <= 8; size += 1) {
    it(`queue helpers work with ${size} people`, () => {
      const of = grown(size);
      expect(people(of)).toHaveLength(size);
      expect(items(of).length).toBeGreaterThan(0);
      for (const item of items(of)) expect(() => rowReads(of, item)).not.toThrow();
    });
  }
});
