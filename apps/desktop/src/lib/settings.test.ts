// <wtl> project: orca | file: apps/desktop/src/lib/settings.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { PANES, paneFor, readPlace, step } from "./settings";

describe("the categories", () => {
  it("are the seven of the brief, in order", () => {
    expect(PANES).toEqual(["profile", "player", "sky", "friends", "privacy", "updates", "help"]);
  });

  it("open where the way in belongs: only the update button goes to Updates", () => {
    expect(paneFor("update")).toBe("updates");
    expect(paneFor("friends")).toBe("friends");
    expect(paneFor("home")).toBe("profile");
    expect(paneFor("pod")).toBe("profile");
  });

  it("follow the arrow keys round, and Home and End", () => {
    expect(step("profile", "ArrowUp")).toBe("help");
    expect(step("help", "ArrowDown")).toBe("profile");
    expect(step("sky", "ArrowDown")).toBe("friends");
    expect(step("sky", "End")).toBe("help");
    expect(step("sky", "Home")).toBe("profile");
    expect(step("sky", "a")).toBeNull();
  });
});

describe("a typed place for the sky", () => {
  it("is kept when both are numbers in range", () => {
    expect(readPlace("40.7", "-74")).toEqual({ kind: "place", lat: 40.7, lon: -74 });
    expect(readPlace(" 90 ", "180")).toEqual({ kind: "place", lat: 90, lon: 180 });
    expect(readPlace("-.5", "+3.")).toEqual({ kind: "place", lat: -0.5, lon: 3 });
  });

  it("is refused past the poles or the date line, never read as something else", () => {
    // From the audit of a11b1b0: latitude 91 fell back to Sunrise with the switch on.
    expect(readPlace("91", "0")).toEqual({ kind: "range" });
    expect(readPlace("0", "-180.5")).toEqual({ kind: "range" });
  });

  it("refuses text that only begins with a number", () => {
    // From the same audit: "34oops" became 34.
    expect(readPlace("34oops", "10")).toEqual({ kind: "range" });
    expect(readPlace("1e2", "10")).toEqual({ kind: "range" });
    expect(readPlace("40,7", "10")).toEqual({ kind: "range" });
  });

  it("asks for both fields, and clears only when both are empty", () => {
    expect(readPlace("40", "")).toEqual({ kind: "both" });
    expect(readPlace("", " ")).toEqual({ kind: "clear" });
  });
});
