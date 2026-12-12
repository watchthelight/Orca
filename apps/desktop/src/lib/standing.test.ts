// <wtl> project: orca | file: apps/desktop/src/lib/standing.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { players } from "../strings/players";
import { pod as words } from "../strings/pod";
import type { PodView, Telemetry } from "./pod";
import { standing } from "./standing";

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
