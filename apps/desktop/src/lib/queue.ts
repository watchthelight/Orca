// <wtl> project: orca | file: apps/desktop/src/lib/queue.ts | author: watchthelight </wtl>
// Small rules of the queue list that the component leans on, kept apart so they can be tested
// without a page.

/**
 * The row that takes the keyboard focus when the row at `index` goes away: the one after it,
 * or the one before it at the end of the list, or null when the list is then empty.
 */
export function neighbourOf(ids: readonly string[], index: number): string | null {
  if (index < 0 || index >= ids.length) return null;
  return ids[index + 1] ?? ids[index - 1] ?? null;
}
