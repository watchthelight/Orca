// <wtl> project: orca | file: apps/desktop/src/lib/motion.ts | author: watchthelight </wtl>
// Orca's motion, in one place. The same numbers are CSS custom properties in styles/tokens.css,
// and motion.test.ts holds the two together. docs/design/motion.md says where each value comes
// from and when to use it.
//
// Motion here explains a change: where something came from, where it went, what caused it.
// Exits are shorter than entrances, nothing overshoots, and nothing waits for an animation
// before it takes the next input.

/** Durations in milliseconds, by what moves. */
export const DURATION = {
  /** Hover, press, focus: the answer to a pointer or a key. */
  press: 100,
  /** A control changing state: a switch, a selection, a row's actions showing. */
  state: 150,
  /** Something arriving on the screen. */
  enter: 220,
  /** Something leaving. About two thirds of an arrival. */
  exit: 150,
  /** A menu or popover opening, and closing. */
  menuIn: 167,
  menuOut: 83,
  /** A screen arriving over the one it replaces. */
  screen: 200,
  /** The screen that is replaced, going while the next arrives over it. */
  screenOut: 140,
  /** How long the arriving screen holds back, so the two are on top of each other only briefly. */
  screenLag: 50,
  /** Rows moving to new places: a reorder, a row made room for, an insert. */
  move: 240,
  /** A cover taking the place of another, on the stage and behind it. */
  art: 400,
  /** How long a success stays still on screen before it goes: long enough to be felt, short
   *  enough not to keep anyone waiting. Nothing waits on it; the next input is taken at once. */
  hold: 900,
} as const;

/**
 * How long a change may wait for the host before the screen shows that it is waiting, in
 * milliseconds. An answer that comes sooner, as nearly all do, shows nothing. It is a wait
 * counted in script, not a movement, so it has no twin in the stylesheet.
 */
export const WAIT_MS = 180;

/**
 * The blur that softens two things crossing in one place, in pixels: a label changing on its
 * button, a small column of a screen giving way to the next. It is small, short and only ever
 * on a small element, never on the window (docs/design/motion.md, "Screens").
 */
export const SOFT_PX = 2;

/** Easing curves as CSS timing functions. */
export const EASE = {
  /** Most movement on the screen: fast start, long soft landing. */
  standard: "cubic-bezier(0.2, 0, 0, 1)",
  /** Arrivals: decelerate into place. */
  enter: "cubic-bezier(0, 0, 0, 1)",
  /** Departures: accelerate away. */
  exit: "cubic-bezier(0.3, 0, 1, 1)",
  /** Light and color in the background, where no edge moves. */
  ambient: "cubic-bezier(0.33, 0, 0.67, 1)",
} as const;

/** A spring with no overshoot, described as Apple describes one: how quickly it responds. */
export interface Spring {
  /** Seconds for the spring to cover most of the way. */
  response: number;
}

/** Layout moves and the settling of a dropped row. */
export const SPRING_SMOOTH: Spring = { response: 0.42 };
/** Small, quick settles. */
export const SPRING_SNAPPY: Spring = { response: 0.3 };

/**
 * Where a critically damped spring released from 0 is after `t` seconds, from 0 to 1. With a
 * damping ratio of 1 it never passes its target, so it cannot bounce.
 */
export function springAt(spring: Spring, t: number): number {
  const omega = (2 * Math.PI) / spring.response;
  return 1 - (1 + omega * t) * Math.exp(-omega * t);
}

/** How long the spring takes to come within 0.1 percent of its target, in milliseconds. */
export function springDuration(spring: Spring): number {
  let t = 0;
  while (springAt(spring, t) < 0.999) t += 0.002;
  return Math.round(t * 1000);
}

/**
 * The spring as a CSS `linear()` timing function, so it runs on the compositor like any other
 * curve. 40 points keep the curve within 0.4 percent of the spring.
 */
export function springEasing(spring: Spring, points = 40): string {
  const total = springDuration(spring) / 1000;
  const stops: string[] = [];
  for (let i = 0; i <= points; i += 1) {
    const value = i === points ? 1 : springAt(spring, (total * i) / points);
    stops.push(String(Math.round(value * 10000) / 10000));
  }
  return `linear(${stops.join(", ")})`;
}

const query = typeof window === "undefined" ? null : window.matchMedia("(prefers-reduced-motion: reduce)");

/**
 * Whether the listener asked Windows for less motion (Settings, Accessibility, Visual effects,
 * Animation effects off). Read at the moment of asking, so a change applies at once.
 */
export function reducedMotion(): boolean {
  return query?.matches ?? false;
}

/** A duration, or 0 when the listener asked for less motion. */
export function motionMs(ms: number): number {
  return reducedMotion() ? 0 : ms;
}
