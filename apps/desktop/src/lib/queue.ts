// <wtl> project: orca | file: apps/desktop/src/lib/queue.ts | author: watchthelight </wtl>
// Small rules of the queue list that the component leans on, kept apart so they can be tested
// without a page.
//
// The host's list is the one that counts (docs/architecture/queue.md). What this side asked for
// and the host has not answered yet is kept apart as intents, and the list on screen is the
// host's with the intents replayed on top. Everything goes by item id, never by position:
// between a press here and the host's answer the other listeners may have added, moved or
// removed rows.
import type { Place } from "./pod";

/**
 * The row that takes the keyboard focus when the row at `index` goes away: the one after it,
 * or the one before it at the end of the list, or null when the list is then empty.
 */
export function neighbourOf(ids: readonly string[], index: number): string | null {
  if (index < 0 || index >= ids.length) return null;
  return ids[index + 1] ?? ids[index - 1] ?? null;
}

/** A change this side asked the Pod for and has no answer to yet. */
export type Intent =
  | { key: number; kind: "move"; item: string; place: Place; answered: boolean }
  | { key: number; kind: "remove"; item: string; answered: boolean };

/**
 * Where `place` is among `ids`, as the host finds it: the index to insert at, or null when the
 * rows it names are gone. `ids` does not hold the row that is being placed.
 */
export function indexOfPlace(ids: readonly string[], place: Place): number | null {
  const at = (id: string): number => ids.indexOf(id);
  switch (place.at) {
    case "next":
      return 0;
    case "end":
      return ids.length;
    case "after":
      return at(place.item) < 0 ? null : at(place.item) + 1;
    case "before":
      return at(place.item) < 0 ? null : at(place.item);
    case "between":
      if (at(place.after) >= 0) return at(place.after) + 1;
      return at(place.before) < 0 ? null : at(place.before);
  }
}

/** The order of `ids` with one move carried out. Unchanged when the row or its place is gone. */
function moved(ids: readonly string[], item: string, place: Place): readonly string[] {
  if (!ids.includes(item)) return ids;
  const rest = ids.filter((id) => id !== item);
  const index = indexOfPlace(rest, place);
  if (index === null) return ids;
  rest.splice(index, 0, item);
  return rest;
}

/**
 * The host's rows as this side shows them: every move that is still unanswered carried out on
 * top, in the order it was asked for. A row waiting to be removed stays where it is until the
 * host has said so. Rows the host no longer has are left out, whatever was asked of them.
 */
export function replay<Row extends { id: string }>(
  rows: readonly Row[],
  intents: readonly Intent[],
): readonly Row[] {
  let ids: readonly string[] = rows.map((row) => row.id);
  let changed = false;
  for (const intent of intents) {
    if (intent.kind !== "move") continue;
    const next = moved(ids, intent.item, intent.place);
    if (next !== ids) changed = true;
    ids = next;
  }
  if (!changed) return rows;
  const byId = new Map(rows.map((row) => [row.id, row]));
  return ids.flatMap((id) => byId.get(id) ?? []);
}

/**
 * Whether the host's rows already show what an intent asked for, so that it has nothing left
 * to say: the row stands in its place, or is gone.
 */
export function shown(ids: readonly string[], intent: Intent): boolean {
  if (!ids.includes(intent.item)) return true;
  if (intent.kind === "remove") return false;
  const after = moved(ids, intent.item, intent.place);
  return after === ids || after.every((id, index) => id === ids[index]);
}

/** What changed between two orders of the host's rows. */
export interface Change {
  /** Rows that are new, in their order. */
  added: string[];
  /** Rows that are gone. */
  removed: string[];
  /** The one row that changed places among the rows both orders have, or null. */
  moved: string | null;
  /** More than one row changed places: a shuffle. */
  reordered: boolean;
}

/**
 * Reads one change of the list from its two orders. A single row that was carried somewhere
 * else is named; when no single row explains the new order, it counts as reordered.
 */
export function changeOf(before: readonly string[], after: readonly string[]): Change {
  const was = new Set(before);
  const is = new Set(after);
  const added = after.filter((id) => !was.has(id));
  const removed = before.filter((id) => !is.has(id));
  const old = before.filter((id) => is.has(id));
  const now = after.filter((id) => was.has(id));
  const at = old.findIndex((id, index) => id !== now[index]);
  if (at < 0) return { added, removed, moved: null, reordered: false };
  // The first place the two orders differ holds the row that left it or the row that came in.
  for (const candidate of [old[at], now[at]]) {
    if (candidate === undefined) continue;
    const left = old.filter((id) => id !== candidate);
    const right = now.filter((id) => id !== candidate);
    if (left.every((id, index) => id === right[index])) {
      return { added, removed, moved: candidate, reordered: false };
    }
  }
  return { added, removed, moved: null, reordered: true };
}
