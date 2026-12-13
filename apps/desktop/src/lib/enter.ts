// <wtl> project: orca | file: apps/desktop/src/lib/enter.ts | author: watchthelight </wtl>
// The arrival of a screen: it fades in where it stands, over the light behind the window. The
// screen it replaces goes at once, so nothing waits for an animation and nothing shows two
// screens at the same time. A screen that arrives while another is still fading in simply takes
// its place. docs/design/motion.md, "Screens".
import { DURATION, motionMs } from "./motion";

/** Svelte's `in:` transition for a screen. Opacity only, so the compositor draws it. */
export function screenIn(_node: Element): { duration: number; easing: (t: number) => number; css: (t: number) => string } {
  return {
    duration: motionMs(DURATION.screen),
    // The enter curve, cubic-bezier(0, 0, 0, 1), is very close to an exponential ease out.
    easing: (t) => (t >= 1 ? 1 : 1 - Math.pow(2, -10 * t)),
    css: (t) => `opacity: ${t}`,
  };
}
