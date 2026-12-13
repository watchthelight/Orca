// <wtl> project: orca | file: apps/desktop/src/lib/invite.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";

import { linkToCopy } from "./invite";

const ticket = "AQ3k".padEnd(114, "x");

describe("linkToCopy", () => {
  it("gives a ticket link its HTTPS form", () => {
    expect(linkToCopy(`orca://join/${ticket}`)).toBe(
      `https://orca.watchthelight.org/join#${ticket}`,
    );
  });

  it("leaves a code link and anything else as it is", () => {
    expect(linkToCopy("orca://join/K7VX4P")).toBe("orca://join/K7VX4P");
    expect(linkToCopy("orca://join/bad ticket/")).toBe("orca://join/bad ticket/");
    expect(linkToCopy("something else")).toBe("something else");
  });
});
