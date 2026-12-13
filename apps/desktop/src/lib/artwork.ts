// <wtl> project: orca | file: apps/desktop/src/lib/artwork.ts | author: watchthelight </wtl>
// How long the stage keeps the cover before under a new one.
import { DURATION } from "./motion";

/** The length of the cover's fade: `--t-art`, held equal by lib/motion.test.ts. */
export const ART_FADE_MS = DURATION.art;

/**
 * How long the cover before stays under the new one. With reduced motion there is no fade and it
 * goes at once. Otherwise it goes when the fade ends, and at the latest a little after, for a
 * fade that never reports its end (a window in the tray draws nothing).
 */
export function underFor(reducedMotion: boolean): number {
  return reducedMotion ? 0 : ART_FADE_MS + 150;
}
