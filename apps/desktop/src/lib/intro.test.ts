// <wtl> project: orca | file: apps/desktop/src/lib/intro.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { NEW_PAGES, WHOLE_AGAIN, introOwed, introSteps, older } from "./intro";
import { INTRO_VERSION } from "./profile";

describe("what of the intro a listener still has to see", () => {
  it("is all of it for somebody new", () => {
    expect(introOwed(null, INTRO_VERSION)).toBe("all");
  });

  it("is all of it, once, for everyone who finished an intro before 2.0", () => {
    // 1.2.0 is what every release before the sky kept, 1.8.3 what 1.8.3 to 1.9.0 kept.
    expect(INTRO_VERSION).toBe(WHOLE_AGAIN);
    for (const seen of ["1.2.0", "1.8.3", "1.9.0", "anything else"]) {
      expect(introOwed(seen, INTRO_VERSION)).toBe("all");
    }
  });

  it("is the new pages for somebody who finished an intro since 2.0", () => {
    expect(introOwed("2.0.0", "2.1.0")).toBe("new");
  });

  it("is nothing once this version's was finished", () => {
    expect(introOwed(INTRO_VERSION, INTRO_VERSION)).toBe("none");
  });
});

describe("the pages", () => {
  it("are the whole intro for somebody new: friends, the two picture pages, then privacy", () => {
    expect(introSteps("all", true, true)).toEqual(["welcome", "about", "sky", "friends", "picture", "discord", "privacy"]);
    expect(introSteps("all", true)).toEqual(["welcome", "about", "sky", "friends", "picture", "privacy"]);
    expect(introSteps("all", false, true)).toEqual(["welcome", "about", "sky", "friends", "privacy"]);
  });

  it("are only the sky for somebody who has seen the rest", () => {
    expect(introSteps("new", true)).toEqual(["sky"]);
    expect(introSteps("new", false)).toEqual(["sky"]);
  });

  it("name the version that brought the sky", () => {
    expect(NEW_PAGES).toEqual([{ step: "sky", since: "1.8.3" }]);
    // Every new page is one the whole intro has too.
    for (const page of NEW_PAGES) expect(introSteps("all", true)).toContain(page.step);
  });
});

describe("which version comes first", () => {
  it("compares numbers, not text", () => {
    expect(older("1.9.0", "2.0.0")).toBe(true);
    expect(older("1.10.0", "1.9.0")).toBe(false);
    expect(older("2.0.0", "2.0.0")).toBe(false);
    expect(older("2.0.1", "2.0.0")).toBe(false);
  });

  it("puts something that is not a version first", () => {
    expect(older("", "2.0.0")).toBe(true);
    expect(older("1.2", "2.0.0")).toBe(true);
  });
});
