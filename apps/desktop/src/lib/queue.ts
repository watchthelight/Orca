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
  /** Two neighbours that changed places with each other, as they now stand, or null. The two
   *  orders cannot say which of them was carried, so neither is named as moved. */
  swapped: [string, string] | null;
  /** More than one row changed places: a shuffle. */
  reordered: boolean;
}

/**
 * Reads one change of the list from its two orders. A single row that was carried somewhere
 * else is named. Two neighbours that changed places are named as a swap, because carrying the
 * one down and carrying the other up give the same two orders. When no single row explains the
 * new order, it counts as reordered.
 */
export function changeOf(before: readonly string[], after: readonly string[]): Change {
  const was = new Set(before);
  const is = new Set(after);
  const added = after.filter((id) => !was.has(id));
  const removed = before.filter((id) => !is.has(id));
  const old = before.filter((id) => is.has(id));
  const now = after.filter((id) => was.has(id));
  const at = old.findIndex((id, index) => id !== now[index]);
  const none = { added, removed, moved: null, swapped: null, reordered: false };
  if (at < 0) return none;
  // The first place the two orders differ holds the row that left it or the row that came in.
  const explains = (candidate: string | undefined): candidate is string => {
    if (candidate === undefined) return false;
    const left = old.filter((id) => id !== candidate);
    const right = now.filter((id) => id !== candidate);
    return left.every((id, index) => id === right[index]);
  };
  const left = old[at];
  const came = now[at];
  if (explains(left) && explains(came)) return { ...none, swapped: [came, left] };
  if (explains(left)) return { ...none, moved: left };
  if (explains(came)) return { ...none, moved: came };
  return { ...none, reordered: true };
}

/** What news about a queue is read from: the rows to come in their order, and every row the
 *  queue holds in any part, played, playing or to come. */
export interface Held {
  upcoming: readonly string[];
  known: ReadonlySet<string>;
}

/** What the other listeners did between two queues of the host. */
export interface News {
  /** Rows that are new to the queue. A track that comes back from what was played is not. */
  added: string[];
  /** Rows that left the queue altogether. A track whose turn came is not one. */
  removed: string[];
  /** The one row that was carried somewhere else, or null. */
  moved: string | null;
  /** Two neighbours that changed places, as they now stand, or null. */
  swapped: [string, string] | null;
  /** The order changed and no single row explains it. */
  reordered: boolean;
}

/**
 * Reads what the others did from two queues the host described. Both have to be the host's
 * own: a queue with this side's unanswered requests drawn in says what was asked for, not what
 * the host holds. `own` names the rows this side changed itself between the two, and they are
 * left out, so its own move is not told as somebody else's and does not hide a move that
 * somebody else made in the same step.
 */
export function newsOf(before: Held, after: Held, own: ReadonlySet<string>): News {
  const added = after.upcoming.filter((id) => !before.known.has(id));
  const removed = before.upcoming.filter((id) => !after.known.has(id) && !own.has(id));
  const order = changeOf(
    before.upcoming.filter((id) => !own.has(id)),
    after.upcoming.filter((id) => !own.has(id)),
  );
  return { added, removed, moved: order.moved, swapped: order.swapped, reordered: order.reordered };
}

/** A row this side moved, whose move has not been said yet. */
export interface Unsaid {
  item: string;
  /** The host agreed to at least one of this side's moves of the row. */
  accepted: boolean;
}

/**
 * Which of this side's moves can be said now, and which wait. A row's move is said once: when
 * no change of this side for that row is still on its way or waiting to show in the host's
 * list, and with the place the host's list gives the row then, counted from 0. So a second
 * move that the host refuses cannot leave a place said that the row never had. A row whose
 * every move was refused is dropped without a word, and so is a row that is gone.
 */
export function movesToSay(
  unsaid: readonly Unsaid[],
  intents: readonly Intent[],
  host: readonly string[],
): { say: { item: string; at: number }[]; keep: Unsaid[] } {
  const say: { item: string; at: number }[] = [];
  const keep: Unsaid[] = [];
  for (const row of unsaid) {
    if (intents.some((intent) => intent.item === row.item)) {
      keep.push(row);
      continue;
    }
    const at = host.indexOf(row.item);
    if (row.accepted && at >= 0) say.push({ item: row.item, at });
  }
  return { say, keep };
}
