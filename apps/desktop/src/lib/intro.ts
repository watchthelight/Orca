// <wtl> project: orca | file: apps/desktop/src/lib/intro.ts | author: watchthelight </wtl>
// Which pages of the intro one listener still has to see. Somebody new sees all of it. Somebody
// who saw an earlier version's intro sees only the pages that are new since, once, on the first
// start of the version that brought them: a new page asks something of them that the old intro
// could not have asked.

export type IntroStep = "welcome" | "about" | "picture" | "sky" | "privacy";

/** What is owed: the whole intro, only its new pages, or nothing. */
export type IntroOwed = "all" | "new" | "none";

/** The pages that came after the first intro, each with the version that brought it. */
export const NEW_PAGES: readonly { step: IntroStep; since: string }[] = [{ step: "sky", since: "1.8.3" }];

/**
 * From what was kept when an intro was last finished (`seen`: the version of that intro, or
 * null for never) and the version of this build's intro.
 */
export function introOwed(seen: string | null, current: string): IntroOwed {
  if (seen === current) return "none";
  return seen === null ? "all" : "new";
}

/** The pages to show, in order. `picture` is whether this build can offer the picture page. */
export function introSteps(owed: "all" | "new", picture: boolean): IntroStep[] {
  if (owed === "new") return NEW_PAGES.map((page) => page.step);
  return picture ? ["welcome", "about", "picture", "sky", "privacy"] : ["welcome", "about", "sky", "privacy"];
}
