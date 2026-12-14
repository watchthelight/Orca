// <wtl> project: orca | file: apps/desktop/src/lib/audit-2.0.test.ts | author: watchthelight </wtl>
// Reproductions for docs/design/audit-2.0.md. Each test states what should hold. Where the
// defect stands it is written with `it.fails`, so the suite stays green and the day the defect
// is fixed the mark fails and says to remove it.
import { describe, expect, it } from "vitest";
import { pod as words } from "../strings/pod";
import { type Participant, type PeerStatus, type PodView, seat, type Telemetry } from "./pod";
import { heldTogether, standing, stripOf } from "./standing";

const files = import.meta.glob("../../fixtures/pod/*.json", { eager: true, import: "default" });
function file<T>(name: string): T {
  const found = files[`../../fixtures/pod/${name}.json`];
  if (found === undefined) throw new Error(`fixtures/pod has no ${name}.json`);
  return structuredClone(found) as T;
}

/** The host's view with seven guests, all present. */
function crowded(): PodView {
  const base = file<PodView>("playing");
  const first = base.guests[0];
  if (first === undefined) throw new Error("the playing view has a guest");
  const guests: Participant[] = [];
  for (let at = 1; at <= 7; at += 1) {
    guests.push({ ...structuredClone(first), id: at as Participant["id"], name: `Guest ${at}`, presence: "here" });
  }
  return { ...base, guests };
}

/** The host's reading with the first `reports` guests having reported, all locked. */
function reading(reports: number): Telemetry {
  const base = file<Telemetry>("telemetry-host");
  const status = base.theirs as PeerStatus;
  const others = [];
  for (let at = 1; at <= reports; at += 1) others.push({ who: at as Participant["id"], status: { ...status } });
  return { ...base, mine: { ...base.mine, lock: "locked" }, theirs: reports > 0 ? { ...status } : null, others };
}

describe("finding 1: In sync with reports missing", () => {
  it("is what the screens say today with six reports of seven, and with none", () => {
    // Measured behaviour, kept so that a change of it is seen.
    expect(heldTogether(crowded(), reading(6))).toBe("held");
    expect(heldTogether(crowded(), reading(0))).toBe("held");
    expect(standing(crowded(), reading(0)).text).toBe(words.inSync);
    expect(stripOf(crowded(), reading(0))?.lock).toBe(words.inSync);
  });

  it.fails("does not say In sync while a guest who is here has sent no report", () => {
    expect(heldTogether(crowded(), reading(6))).not.toBe("held");
    expect(heldTogether(crowded(), reading(0))).not.toBe("held");
  });

  it("says In sync once all seven reports are in and locked", () => {
    expect(heldTogether(crowded(), reading(7))).toBe("held");
  });
});

describe("finding 2: credit goes by seat", () => {
  it("shows no name for a seat nobody holds and the new name for a seat somebody else took", () => {
    const view = crowded();
    const item = view.queue.current;
    if (item === null) throw new Error("the playing view has a current item");
    item.added_by = 1;
    const kai = view.guests.find((guest) => guest.id === 1);
    if (kai === undefined) throw new Error("seat 1");
    kai.name = "Kai";
    expect(seat(view, item.added_by)?.name).toBe("Kai");
    // Kai leaves: the engine drops the seat from the view.
    const gone: PodView = { ...view, guests: view.guests.filter((guest) => guest.id !== 1) };
    expect(seat(gone, item.added_by)).toBeNull();
    // Jules takes seat 1.
    const jules: PodView = { ...gone, guests: [{ ...kai, name: "Jules" }, ...gone.guests] };
    expect(seat(jules, item.added_by)?.name).toBe("Jules");
  });
});
