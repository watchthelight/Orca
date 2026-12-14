// <wtl> project: orca | file: apps/desktop/src/lib/standing.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { players } from "../strings/players";
import { pod as words } from "../strings/pod";
import type { PodView, Telemetry } from "./pod";
import { heldTogether, jumpOff, queueOff, refusalWords, standing, stripOf, troubleOf } from "./standing";

// Views and readings a real engine made (fixtures/pod/).
const files = import.meta.glob("../../fixtures/pod/*.json", { eager: true, import: "default" });

function file<T>(name: string): T {
  const found = files[`../../fixtures/pod/${name}.json`];
  if (found === undefined) throw new Error(`fixtures/pod has no ${name}.json`);
  return structuredClone(found) as T;
}

const view = (name: string) => file<PodView>(name);
const locked = file<Telemetry>("telemetry-host");

describe("the compact player's line", () => {
  it("says in sync only while the players are held together", () => {
    expect(standing(view("playing"), locked)).toEqual({ text: words.inSync, settled: true });
    expect(standing(view("playing"), null)).toEqual({
      text: players.presence.connected,
      settled: false,
    });
  });

  it("puts the connection before everything else", () => {
    expect(standing(view("away-guest"), locked).text).toBe(words.reconnecting);
    expect(standing(view("over-ended"), locked).text).toBe(words.over.endedByYou);
  });

  it("tells the host who is at the door and that nobody has come yet", () => {
    expect(standing(view("host-asking"), null).text).toBe(words.wantsToJoin("Friend"));
    expect(standing(view("host-waiting"), null).text).toBe(words.waitingForFriend);
  });

  it("names this side's trouble before it says in sync", () => {
    const silent = view("playing");
    silent.player.state = "absent";
    const service = words.services[silent.player.provider];
    expect(standing(silent, locked)).toEqual({ text: words.playerAbsent(service), settled: false });
  });
});

describe("what may be done from here", () => {
  it("lets the host change the queue and play a row while the Pod is open", () => {
    expect(queueOff(view("playing"))).toBeNull();
    expect(jumpOff(view("playing"))).toBeNull();
  });

  it("says why not while the connection is away", () => {
    expect(queueOff(view("away-guest"))).toBe(words.reconnecting);
    expect(jumpOff(view("away-guest"))).toBe(words.reconnecting);
  });

  it("keeps the queue and playback apart for a guest", () => {
    const guest = view("playing-guest");
    guest.permissions = { queue: true, playback: false };
    expect(queueOff(guest)).toBeNull();
    expect(jumpOff(guest)).toBe(words.playbackLocked);
    guest.permissions = { queue: false, playback: true };
    expect(queueOff(guest)).toBe(words.queueLocked);
    expect(jumpOff(guest)).toBeNull();
  });
});

describe("in sync", () => {
  it("counts the friend's side too", () => {
    const reading = structuredClone(locked);
    expect(heldTogether(view("playing"), reading)).toBe("held");
    if (reading.theirs === null) throw new Error("the host reading has the guest's side");
    // The host reads each guest's report by its seat, and the first guest's is in `theirs`
    // as well, where a guest reads the host's.
    reading.theirs.lock = "acquiring";
    for (const seat of reading.others ?? []) seat.status.lock = "acquiring";
    expect(heldTogether(view("playing"), reading)).toBe("settling");
    expect(standing(view("playing"), reading).text).toBe(words.syncing);
    expect(stripOf(view("playing"), reading)?.settled).toBe(false);
  });

  it("says nothing about sync once the friend has gone or the clock is old", () => {
    const alone = view("playing");
    const other = alone.role === "host" ? (alone.guests[0] ?? null) : alone.host;
    if (other === null) throw new Error("the playing view has two people");
    other.presence = "reconnecting";
    expect(heldTogether(alone, locked)).toBeNull();
    const old = file<Telemetry>("telemetry-guest");
    if (old.clock === null) throw new Error("the guest reading has a clock");
    old.clock.stale = true;
    expect(heldTogether(view("playing-guest"), old)).toBeNull();
    expect(stripOf(view("playing-guest"), old)?.stale).toBe(true);
  });
});

describe("the preview line", () => {
  it("names the music service and what to do", () => {
    const preview = view("playing");
    preview.player.preview = true;
    const service = words.services[preview.player.provider];
    expect(troubleOf(preview)).toBe(words.preview(service));
    expect(words.preview(service)).toContain(`Sign in to ${service}`);
  });
});

describe("what a refusal says", () => {
  const notAllowed = { kind: "rejected", reason: "not_allowed" } as const;
  const guest = (queue: boolean, playback: boolean): PodView => ({
    ...view("playing-guest"),
    permissions: { queue, playback },
  });

  it("names the queue lock when the view confirms it", () => {
    expect(refusalWords(guest(false, true), notAllowed)).toBe(words.queueLocked);
  });

  it("names the playback lock when that is what is locked", () => {
    expect(refusalWords(guest(true, false), notAllowed)).toBe(words.playbackLocked);
  });

  it("names both when both are locked", () => {
    expect(refusalWords(guest(false, false), notAllowed)).toBe(words.bothLocked);
  });

  it("claims no lock when the view shows none: the refusal alone does not say why", () => {
    const said = refusalWords(guest(true, true), notAllowed);
    expect(said).not.toBe(words.queueLocked);
    expect(said).not.toBe(words.playbackLocked);
    expect(said).toBe(words.refusal(notAllowed));
  });

  it("leaves every other refusal to its own words", () => {
    const gone = { kind: "rejected", reason: "gone" } as const;
    expect(refusalWords(guest(false, false), gone)).toBe(words.refusal(gone));
  });
});

describe("a search the service refused", () => {
  const refused = { kind: "refused" } as const;

  it("sends only a TIDAL listener to the sign-in, the one service that has one in Orca", () => {
    expect(words.findFailure(refused, words.services.tidal)).toContain("sign in again");
    expect(words.findFailure(refused, words.services.spotify)).not.toMatch(/sign|user list/i);
    expect(words.findFailure(refused)).not.toMatch(/sign|user list/i);
  });
});
