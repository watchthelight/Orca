// <wtl> project: orca | file: apps/desktop/src/lib/intro.ts | author: watchthelight </wtl>
// Which pages of the intro one listener still has to see. Somebody new sees all of it. Somebody
// who saw an earlier version's intro sees only the pages that are new since, once, on the first
// start of the version that brought them: a new page asks something of them that the old intro
// could not have asked. A version can also ask for the whole intro again from everyone who saw
// an older one (`WHOLE_AGAIN`): 2.0 does, on the owner's word of 2026-12-14, so that people
// updating from 1.x are walked through all of it once, as somebody new is.

export type IntroStep = "welcome" | "about" | "picture" | "discord" | "sky" | "friends" | "privacy";

/** What is owed: the whole intro, only its new pages, or nothing. */
export type IntroOwed = "all" | "new" | "none";

/** Whoever last finished an intro older than this version sees the whole intro once more. */
export const WHOLE_AGAIN = "2.0.0";

/** The pages that came after the first intro, each with the version that brought it. */
export const NEW_PAGES: readonly { step: IntroStep; since: string }[] = [{ step: "sky", since: "1.8.3" }];

/**
 * From what was kept when an intro was last finished (`seen`: the version of that intro, or
 * null for never) and the version of this build's intro.
 */
export function introOwed(seen: string | null, current: string): IntroOwed {
  if (seen === current) return "none";
  if (seen === null || older(seen, WHOLE_AGAIN)) return "all";
  return "new";
}

/** Whether version `one` comes before `other`. Something that is not a version comes before
 * every version: it can only have been kept by an older build. */
export function older(one: string, other: string): boolean {
  const parts = (version: string): number[] | null => {
    const found = /^(\d+)\.(\d+)\.(\d+)$/.exec(version.trim());
    return found === null ? null : found.slice(1).map(Number);
  };
  const a = parts(one);
  const b = parts(other);
  if (b === null) return false;
  if (a === null) return true;
  for (let at = 0; at < 3; at += 1) {
    if (a[at] !== b[at]) return a[at]! < b[at]!;
  }
  return false;
}

/**
 * The pages to show, in order. `picture` is whether this build can offer the picture page, and
 * `discord` whether it can connect Discord for the Discord picture. Friends, then the two picture
 * pages, then privacy: the Discord picture page stands beside the picture page and just before the
 * privacy page with the Discord status, so the Discord choices read as one run. Friends and
 * Discord are asked in the whole intro only, which everyone before 2.0 sees once (WHOLE_AGAIN).
 */
export function introSteps(owed: "all" | "new", picture: boolean, discord = false): IntroStep[] {
  if (owed === "new") return NEW_PAGES.map((page) => page.step);
  const steps: IntroStep[] = ["welcome", "about", "sky", "friends"];
  if (picture) steps.push("picture");
  if (picture && discord) steps.push("discord");
  steps.push("privacy");
  return steps;
}
