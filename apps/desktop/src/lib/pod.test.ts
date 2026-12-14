// <wtl> project: orca | file: apps/desktop/src/lib/pod.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { panelFor, type Panel } from "./pod";

const open = { queue: true, playback: true };
const locked = { queue: false, playback: false };

describe("the panel beside the track", () => {
  it("lets a guest keep the phone panel, whatever the host has locked", () => {
    // 1.8.3 gave guests the phone button. A rule from when the panel was the host's closed it
    // again the moment it opened, so the button did nothing and said nothing.
    expect(panelFor("control", { role: "guest", permissions: open })).toBe("control");
    expect(panelFor("control", { role: "guest", permissions: locked })).toBe("control");
    expect(panelFor("control", { role: "host", permissions: open })).toBe("control");
  });

  it("takes the search away from a guest who may not change the queue, and from nobody else", () => {
    expect(panelFor("add", { role: "guest", permissions: locked })).toBe("queue");
    expect(panelFor("add", { role: "guest", permissions: open })).toBe("add");
    expect(panelFor("add", { role: "host", permissions: locked })).toBe("add");
  });

  it("leaves every other panel as it is", () => {
    for (const panel of ["queue", "sync"] as Panel[]) {
      expect(panelFor(panel, { role: "guest", permissions: locked })).toBe(panel);
    }
  });
});
