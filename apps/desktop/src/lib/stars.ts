// <wtl> project: orca | file: apps/desktop/src/lib/stars.ts | author: watchthelight </wtl>
// The stars of the night sky (chrome/Stars.svelte, docs/design/live-sky.md). They are the same
// stars at every start: their places come from a fixed seed, not from chance, and are counted in
// parts of the window, so a window of any size has the same sky.

/** One star. */
export interface Star {
  /** Its place, in hundredths of the window's width and height. */
  x: number;
  y: number;
  /** Its radius in pixels. */
  r: number;
  /** How bright it is once it is out, 0 to 1. */
  peak: number;
  /** How far the stars have to be out (0 to 1) before this one begins to show. The bright ones
   * come first, as they do in a sky that is going dark. */
  from: number;
}

/** How much of the way out one star takes to come up. */
export const STAR_RISE = 0.3;

/** A small generator of numbers from a seed (mulberry32): the same seed, the same numbers. */
function numbers(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The stars: `count` of them from one seed. Most are faint and a few are bright. */
export function starsOf(count: number, seed: number): Star[] {
  const next = numbers(seed);
  const stars: Star[] = [];
  for (let i = 0; i < count; i += 1) {
    const x = next() * 100;
    const y = next() * 100;
    // Cubed, so that bright stars are rare.
    const bright = next() ** 3;
    stars.push({
      x: Math.round(x * 100) / 100,
      y: Math.round(y * 100) / 100,
      r: Math.round((0.45 + 0.85 * bright) * 100) / 100,
      peak: Math.round((0.35 + 0.65 * bright) * 100) / 100,
      from: Math.round((1 - STAR_RISE) * (1 - bright) * next() * 1000) / 1000,
    });
  }
  return stars;
}

/** The sky Orca shows. */
export const STARS: readonly Star[] = starsOf(150, 1212);
