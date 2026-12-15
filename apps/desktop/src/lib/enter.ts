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

/** The elements that were told to leave and have not gone yet. */
const leaving = new WeakSet<Element>();

/**
 * Arriving a little after the other has begun to leave, and leaving faster than arriving.
 * A screen that is called back while it leaves turns at once: the hold-back is there so that
 * two full screens never stand on each other, and one that is half gone is not full. Held
 * back, it would go on fading for those 50 ms with the other already leaving, and the window
 * would stand nearly empty (measured: 0.15 of one screen on show; scripts/motion/flow-webview.mjs).
 */
function screenWays(node: Element, css: (t: number) => string): BothWays {
  return (way) => {
    if (way?.direction === "out") {
      leaving.add(node);
      return { duration: motionMs(DURATION.screenOut), easing: depart, css };
    }
    const back = leaving.delete(node);
    return { delay: back ? 0 : motionMs(DURATION.screenLag), duration: motionMs(DURATION.screen), easing: arrive, css };
  };
}

/** A screen arriving or leaving. Opacity only: a screen is as large as the window. */
export function screen(node: Element): BothWays {
  return screenWays(node, fade);
}

/**
 * The small column in the middle of a screen, moving with its screen: sharp when it has
 * arrived, softened while it crosses the other. Used with `|global`, so that it runs when the
 * screen around it changes. The blur is on this small element only, never on the window.
 */
export function soft(node: Element): BothWays {
  return screenWays(node, soften);
}

/**
 * A body of content that takes another's place in one spot, inside a panel that stays: the
 * results of Add tracks when the tab changes or an album is opened. The two cross once, over
 * the time of a change of state, opacity only. The one leaving is inert meanwhile. Used as one
 * transition for both ways (`transition:`), so a body that has to leave while it is still
 * arriving fades from the opacity it has.
 */
export function body(_node: Element): BothWays {
  return () => ({ duration: motionMs(DURATION.state), easing: (t) => t, css: fade });
}

/**
 * A dialog that was answered, going (`out:`). It stays the page's modal dialog while it fades,
 * so nothing under it can be pressed through it, and is closed at the end while it is still in
 * the page, which is when the browser gives the keyboard focus back to what opened it. The
 * fade itself is the style sheet's (`dialog.leaving`, styles/ui.css), over the time a menu
 * takes to close. Without this the screen that showed the dialog took it out of the page at
 * once, and the exit the style sheet has for a closed dialog never ran.
 */
export function dialogOut(node: Element): { duration: number; tick: (t: number) => void } {
  node.classList.add("leaving");
  return {
    duration: motionMs(DURATION.menuOut),
    tick: (t) => {
      if (t === 0 && node instanceof HTMLDialogElement && node.open) node.close();
    },
  };
}

/** A label on a control whose label changed: the two cross in one place. */
export function label(_node: Element): BothWays {
  return (way) =>
    way?.direction !== "out"
      ? { duration: motionMs(DURATION.state), easing: arrive, css: cross }
      : { duration: motionMs(DURATION.press), easing: depart, css: cross };
}
