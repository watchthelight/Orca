// <wtl> project: orca | file: apps/desktop/src/lib/environment.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { shown, showsArtwork, step, sunrise, type Environment, type EnvironmentEvent } from "./environment";

function run(events: EnvironmentEvent[], from: Environment = sunrise): Environment {
  return events.reduce(step, from);
}

const art = (key: string): EnvironmentEvent => ({
  type: "artwork",
  key,
  url: `blob:${key}`,
  brightness: 0.75,
});

describe("the environment", () => {
  it("stays Sunrise until the artwork of the playing recording is ready", () => {
    const waiting = run([{ type: "began", key: "a" }]);
    expect(waiting.phase).toBe("to_luminous");
    expect(showsArtwork(waiting)).toBe(false);
    expect(shown(step(waiting, art("a")))?.key).toBe("a");
  });

  it("never lets an earlier recording's artwork cover a later one", () => {
    const skipped = run([{ type: "began", key: "a" }, { type: "began", key: "b" }, art("a")]);
    expect(showsArtwork(skipped)).toBe(false);
    const late = run([art("b"), { type: "began", key: "c" }, art("b"), art("a")], skipped);
    expect(late.phase).toBe("track_transition");
    expect(shown(late)?.key).toBe("b");
  });

  it("prepares the next artwork in the buffer that is not on screen", () => {
    const first = run([{ type: "began", key: "a" }, art("a")]);
    const next = run([{ type: "began", key: "b" }], first);
    expect(shown(next)?.key).toBe("a");
    const second = step(next, art("b"));
    expect(second.front).not.toBe(first.front);
    expect(second.buffers[first.front]?.key).toBe("a");
    expect(shown(second)?.key).toBe("b");
  });

  it("returns to Sunrise when playback is cleared or a recording has no artwork", () => {
    const playing = run([{ type: "began", key: "a" }, art("a")]);
    const cleared = step(playing, { type: "cleared" });
    expect(cleared.phase).toBe("to_sunrise");
    expect(step(cleared, { type: "faded" })).toEqual(sunrise);
    const bare = run([{ type: "began", key: "b" }, { type: "no_artwork", key: "b" }], playing);
    expect(bare.phase).toBe("to_sunrise");
    expect(run([{ type: "began", key: "x" }, { type: "no_artwork", key: "x" }]).phase).toBe("sunrise");
  });
});
