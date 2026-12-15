// <wtl> project: orca | file: apps/desktop/src/lib/rehearsal.ts | author: watchthelight </wtl>
// What a part of the interface needs to draw itself once out of sight before anyone asks for
// it (chrome/Sundial.svelte, docs/design/sun-dial-frames.md "The rehearsal").
//
// The browser's graphics process builds a program for every new way of drawing the first time
// it meets one, and waits for it: 6 to 29 ms each time on a browser profile that never drew
// the thing, in the middle of the movement that needed it. The programs are kept, in memory
// and in the profile. So a part that moves draws every state it can be in once, where nobody
// sees it, while nothing else moves. This file knows when that is, and how to walk a state
// through its frames. It does not know what is drawn.

/** How many presses are down, and when a hand last did anything. */
let down = 0;
let last = Number.NEGATIVE_INFINITY;
let watching = false;

/** Starts noting what the hand does. Listens once, however often it is asked. */
export function watchHand(): void {
  if (watching || typeof window === "undefined") return;
  watching = true;
  const now = (): void => {
    last = performance.now();
  };
  const options = { capture: true, passive: true } as const;
  window.addEventListener(
    "pointerdown",
    () => {
      down += 1;
      now();
    },
    options,
  );
  for (const name of ["pointerup", "pointercancel"]) {
    window.addEventListener(
      name,
      () => {
        down = Math.max(0, down - 1);
        now();
      },
      options,
    );
  }
  window.addEventListener("keydown", now, options);
  window.addEventListener("wheel", now, options);
}

/** A press is down, or a press, a key or the wheel was used within the last `within` ms. */
export function handBusy(within: number): boolean {
  return down > 0 || performance.now() - last < within;
}

/** Something on the page is on its way: a transition or an animation that ends. One that
 * runs for ever, like a mark that turns while something loads, does not count. */
export function pageMoving(): boolean {
  if (typeof document === "undefined" || typeof document.getAnimations !== "function") return false;
  return document.getAnimations().some((one) => {
    if (one.playState !== "running") return false;
    const end = one.effect?.getComputedTiming().endTime;
    return typeof end === "number" && Number.isFinite(end);
  });
}

/** The next frame the browser draws. */
export function nextFrame(): Promise<void> {
  return new Promise((done) => requestAnimationFrame(() => done()));
}

/** The numbers from `from` to `to` in `steps` even steps, both ends included. */
export function sweep(from: number, to: number, steps: number): number[] {
  const count = Math.max(1, Math.round(steps));
  return Array.from({ length: count + 1 }, (_, at) => from + ((to - from) * at) / count);
}

/**
 * Walks every transition that is running under `root` through `steps` frames, from its
 * beginning to its end, whatever its own length. A transition left to the clock is drawn at
 * as many places as the display has frames in its time: a slow display would skip states a
 * fast one draws. `shown` resolves when a state has been drawn.
 */
export async function walkTransitions(root: Element, steps: number, shown: () => Promise<void>): Promise<void> {
  // A frame first: the style that changed has to be worked out before its transitions exist.
  await shown();
  const running = root.getAnimations({ subtree: true }).filter((one) => one.playState === "running");
  const lengths = running.map((one) => {
    const end = one.effect?.getComputedTiming().endTime;
    return typeof end === "number" && Number.isFinite(end) ? end : 0;
  });
  for (const one of running) one.pause();
  for (const part of sweep(0, 1, steps)) {
    running.forEach((one, at) => {
      one.currentTime = (lengths[at] ?? 0) * part;
    });
    await shown();
  }
  for (const one of running) one.finish();
  await shown();
}
