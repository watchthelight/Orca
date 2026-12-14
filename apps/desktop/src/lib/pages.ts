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

/** Rows that start their entrance within this many ms of each other are one list arriving. */
const ONE_ARRIVAL_MS = 50;
let arrivalAt = -Infinity;
let inArrival = 0;

/**
 * A Svelte action for one row of results: it rises a little, grows from SCALE_FROM and fades in.
 * Rows that mount together are one arrival and come in top-down, in the order they mount, which
 * is the order on screen. A row added later starts an arrival of its own.
 */
export function rowIn(row: HTMLElement): void {
  const now = performance.now();
  if (now - arrivalAt > ONE_ARRIVAL_MS) inArrival = 0;
  arrivalAt = now;
  const place = inArrival;
  inArrival += 1;
  if (motionMs(1) === 0) return;
  row.animate(
    [
      { opacity: 0, transform: `translateY(6px) scale(${SCALE_FROM})` },
      { opacity: 1, transform: "none" },
    ],
    {
      duration: springDuration(SPRING_SMOOTH),
      easing: springEasing(SPRING_SMOOTH),
      delay: staggerMs(place),
      fill: "backwards",
    },
  );
}

/** Resolves once a picture is fetched and decoded, so it shows whole when its row arrives. */
export function decoded(url: string | null): Promise<void> {
  if (url === null) return Promise.resolve();
  const picture = new Image();
  picture.src = url;
  return picture.decode().catch(() => undefined);
}