// <wtl> project: orca | file: apps/desktop/src/lib/enter.ts | author: watchthelight </wtl>
// One screen giving way to the next, as one movement: the screen that is replaced fades out
// while the next fades in over it, in the same place, so the window is never empty and never
// shows two finished screens. Nothing slides or grows. Small things that cross in one place (a
// column of a screen, a label on its button) are softened by a blur of two pixels while they
// cross. docs/design/motion.md, "Screens".
//
// These are Svelte transitions. Svelte runs them as Web Animations, so the compositor draws
// them. Each is one transition for both ways (`transition:`), which is what lets Svelte start
// the way out from where the way in stands: a screen that has to leave while it is still
// arriving fades out from the opacity it has, and does not jump to full first. Arriving and
// leaving still have their own time and curve, chosen when the movement starts.
import { DURATION, SOFT_PX, motionMs } from "./motion";

interface Movement {
  delay?: number;
  duration: number;
  easing: (t: number) => number;
  css: (t: number) => string;
}

/** A cubic Bezier curve from 0,0 to 1,1 as a function of progress, as CSS defines one. */
export function bezier(x1: number, y1: number, x2: number, y2: number): (x: number) => number {
  const at = (a: number, b: number, t: number): number => {
    const u = 1 - t;
    return 3 * u * u * t * a + 3 * u * t * t * b + t * t * t;
  };
  return (x) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    // The curve's x rises with t, so the t for this x is found by halving.
    let low = 0;
    let high = 1;
    for (let step = 0; step < 24; step += 1) {
      const middle = (low + high) / 2;
      if (at(x1, x2, middle) < x) low = middle;
      else high = middle;
    }
    return at(y1, y2, (low + high) / 2);
  };
}

/** The enter and exit curves of lib/motion.ts (EASE.enter, EASE.exit), for script. */
const arrive = bezier(0, 0, 0, 1);
const depart = bezier(0.3, 0, 1, 1);

/** One movement for both ways: Svelte says which one when it starts. */
type BothWays = (way?: { direction: "in" | "out" }) => Movement;

const fade = (t: number): string => `opacity: ${t}`;
const soften = (t: number): string => `filter: blur(${((1 - t) * SOFT_PX).toFixed(3)}px)`;
const cross = (t: number): string => `${fade(t)}; ${soften(t)}`;

/** Arriving a little after the other has begun to leave, and leaving faster than arriving. */
function screenWays(css: (t: number) => string): BothWays {
  return (way) =>
    way?.direction !== "out"
      ? { delay: motionMs(DURATION.screenLag), duration: motionMs(DURATION.screen), easing: arrive, css }
      : { duration: motionMs(DURATION.screenOut), easing: depart, css };
}

/** A screen arriving or leaving. Opacity only: a screen is as large as the window. */
export function screen(_node: Element): BothWays {
  return screenWays(fade);
}

/**
 * The small column in the middle of a screen, moving with its screen: sharp when it has
 * arrived, softened while it crosses the other. Used with `|global`, so that it runs when the
 * screen around it changes. The blur is on this small element only, never on the window.
 */
export function soft(_node: Element): BothWays {
  return screenWays(soften);
}

/** A label on a control whose label changed: the two cross in one place. */
export function label(_node: Element): BothWays {
  return (way) =>
    way?.direction !== "out"
      ? { duration: motionMs(DURATION.state), easing: arrive, css: cross }
      : { duration: motionMs(DURATION.press), easing: depart, css: cross };
}
