// <wtl> project: orca | file: apps/desktop/src/lib/drag.ts | author: watchthelight </wtl>
// The arithmetic of a row carried through a list: where it would land, and how far each other
// row moves aside to show it. Counted in rows: `from` is the carried row's place, `to` the gap
// it is over, 0 above the first row and the number of rows below the last.

/** Where the carried row lands among the others when it is let go over gap `to`. */
export function landing(from: number, to: number): number {
  return to > from ? to - 1 : to;
}

/**
 * How far row `index` moves aside, in pixels, while the row from `from`, `height` pixels high,
 * is held over gap `to`. Rows between the two places close the carried row's old place and open
 * its new one; every other row stays.
 */
export function makeRoom(index: number, from: number, to: number, height: number): number {
  if (index === from) return 0;
  if (to > from && index > from && index < to) return -height;
  if (to < from && index >= to && index < from) return height;
  return 0;
}
