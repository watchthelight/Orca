// <wtl> project: orca | file: apps/desktop/src/lib/pages.ts | author: watchthelight </wtl>
// Motion for content that takes the place of other content in one spot: the pages of the intro,
// and lists of results as they come in. docs/design/motion.md, "Pages" and "Results".
//
// A page that leaves slides a little the way the listener is going and fades out on the exit
// curve. The page that arrives comes from the other side; each of its parts lands on a spring
// with no overshoot, the first part first, so the eye reads it top-down. Nothing scales from 0:
// what grows starts at SCALE_FROM.
import { DURATION, SPRING_SMOOTH, motionMs, springDuration, springEasing } from "./motion";

/** Where anything that grows into place starts. Never 0: it should feel like it settles. */
export const SCALE_FROM = 0.97;

/** How far a page travels as it leaves or arrives, in pixels. Small, so it reads as a step. */
const TRAVEL = 28;

/** Svelte's `out:` transition for a page going away. `way` is 1 going forward, -1 back. */
export function pageOut(
  _node: Element,
  { way }: { way: number },
): { duration: number; easing: (t: number) => number; css: (t: number, u: number) => string } {
  return {
    duration: motionMs(DURATION.exit),
    // The exit curve accelerates away; a square is close to cubic-bezier(0.3, 0, 1, 1).
    easing: (t) => t * t,
    css: (t, u) =>
      `opacity: ${t}; transform: translateX(${-way * TRAVEL * u}px) scale(${1 - (1 - SCALE_FROM) * u}); pointer-events: none`,
  };
}

/**
 * Lets the parts of an arriving page land one after the other. Each child of `node` comes in
 * from the side the listener is going to, on the smooth spring. The delays grow by a logarithm,
 * so the first parts follow each other closely and the later ones do not keep the page waiting.
 */
export function arrive(node: HTMLElement, way: number): void {
  const total = motionMs(springDuration(SPRING_SMOOTH));
  if (total === 0) return;
  const parts = Array.from(node.children) as HTMLElement[];
  parts.forEach((part, index) => {
    part.animate(
      [
        { opacity: 0, transform: `translateX(${way * TRAVEL}px) scale(${SCALE_FROM})` },
        { opacity: 1, transform: "none" },
      ],
      {
        duration: total,
        easing: springEasing(SPRING_SMOOTH),
        delay: staggerMs(index),
        fill: "backwards",
      },
    );
  });
}

/**
 * The delay of the part at `index` in a list that comes in top-down: a logarithm of its place,
 * so the first rows come close together and a long list is in view within a moment.
 */
export function staggerMs(index: number): number {
  return Math.round(DURATION.enter * 0.45 * Math.log2(1 + index));
}

/**
 * A Svelte action for one row of results: it fades in where it lies, at once and together with
 * the rows that come with it. Nothing rises and nothing waits its turn: a row can be pressed
 * from the moment it is in the page, so it must be seen from that moment too. A list of
 * results is asked for again and again, and a ceremony on each answer wears.
 */
export function rowIn(row: HTMLElement): void {
  const duration = motionMs(DURATION.state);
  if (duration === 0) return;
  // A whole body that is arriving fades as one (lib/enter.ts, `body`): its rows do not fade
  // a second time inside it.
  if (row.closest("[data-arriving]") !== null) return;
  row.animate([{ opacity: 0.4 }, { opacity: 1 }], { duration, easing: "linear" });
}

/**
 * A Svelte action for a body that arrives as one (lib/enter.ts, `body`) with its rows already
 * in it. The body carries `data-arriving` in its markup, which keeps `rowIn` from fading the
 * rows a second time inside it; this takes the mark off once the body is there, so that rows
 * that come later fade as rows do.
 */
export function arrived(node: HTMLElement): { destroy: () => void } {
  const timer = setTimeout(() => node.removeAttribute("data-arriving"), motionMs(DURATION.state));
  return { destroy: () => clearTimeout(timer) };
}
