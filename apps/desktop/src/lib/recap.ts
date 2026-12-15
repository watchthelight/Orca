// <wtl> project: orca | file: apps/desktop/src/lib/recap.ts | author: watchthelight </wtl>
// The card at the end of a Pod (docs/plans/friends-tab-2.1.md, "Pod recap"): built from this
// side's own copy of the queue as it last stood. Nothing is sent anywhere for it.
import type { Item, ParticipantId, PodView, Reaction } from "./pod";

export interface RecapTrack {
  title: string;
  artists: string;
  reactions: number;
  /** The reactions it got, by kind, in the order the interface shows them. */
  kinds: Partial<Record<Reaction, number>>;
}

export interface RecapPerson {
  name: string;
  /** Titles of the tracks they added that played, in the order they played. */
  titles: string[];
}

export interface Recap {
  played: number;
  top: RecapTrack[];
  people: RecapPerson[];
  most: RecapTrack | null;
}

function trackOf(item: Item): RecapTrack {
  const kinds: Partial<Record<Reaction, number>> = {};
  for (const r of item.reactions ?? []) kinds[r.reaction] = (kinds[r.reaction] ?? 0) + 1;
  return {
    title: item.track.title,
    artists: item.track.artists.join(", "),
    reactions: (item.reactions ?? []).length,
    kinds,
  };
}

/** The recap of a Pod from its last view, or null when no track played. */
export function recapOf(view: PodView): Recap | null {
  const played = [...view.queue.history, ...(view.queue.current === null ? [] : [view.queue.current])];
  if (played.length === 0) return null;
  const names = new Map<ParticipantId, string>();
  for (const person of [view.host, ...view.guests]) if (person !== null) names.set(person.id, person.name);
  const tracks = played.map(trackOf);
  // The top three: most reactions first, and among equals the one that played first.
  const top = tracks
    .map((track, at) => ({ track, at }))
    .sort((x, y) => y.track.reactions - x.track.reactions || x.at - y.at)
    .slice(0, 3)
    .map(({ track }) => track);
  const most = top[0] !== undefined && top[0].reactions > 0 ? top[0] : null;
  const by = new Map<string, string[]>();
  for (const item of played) {
    const name = names.get(item.added_by) ?? "";
    if (!by.has(name)) by.set(name, []);
    by.get(name)?.push(item.track.title);
  }
  const people = [...by.entries()]
    .map(([name, titles]) => ({ name, titles }))
    .sort((x, y) => y.titles.length - x.titles.length);
  return { played: played.length, top, people, most };
}
