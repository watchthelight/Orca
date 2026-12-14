// <wtl> project: orca | file: apps/desktop/src/lib/intro.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { NEW_PAGES, introOwed, introSteps } from "./intro";
import { INTRO_VERSION } from "./profile";

describe("what of the intro a listener still has to see", () => {
  it("is all of it for somebody new", () => {
    expect(introOwed(null, INTRO_VERSION)).toBe("all");
  });

  it("is the new pages for somebody who finished an earlier intro", () => {
    // 1.2.0 is what every release before the sky kept.
    expect(introOwed("1.2.0", INTRO_VERSION)).toBe("new");
    expect(introOwed("anything else", INTRO_VERSION)).toBe("new");
  });

  it("is nothing once this version's was finished", () => {
    expect(introOwed(INTRO_VERSION, INTRO_VERSION)).toBe("none");
  });
});

describe("the pages", () => {
  it("are the whole intro for somebody new, with the sky before privacy", () => {
    expect(introSteps("all", true)).toEqual(["welcome", "about", "picture", "sky", "privacy"]);
    expect(introSteps("all", false)).toEqual(["welcome", "about", "sky", "privacy"]);
  });

  it("are only the sky for somebody who has seen the rest", () => {
    expect(introSteps("new", true)).toEqual(["sky"]);
    expect(introSteps("new", false)).toEqual(["sky"]);
  });

  it("name the version that brought the sky, which is this intro's", () => {
    expect(NEW_PAGES).toEqual([{ step: "sky", since: INTRO_VERSION }]);
    // Every new page is one the whole intro has too.
    for (const page of NEW_PAGES) expect(introSteps("all", true)).toContain(page.step);
  });
});
