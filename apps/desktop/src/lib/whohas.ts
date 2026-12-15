// <wtl> project: orca | file: apps/desktop/src/lib/whohas.ts | author: watchthelight </wtl>
// Who in the Pod can play a track that is not in the queue yet (Orca 2.5, protocol minor 7).
// The page asks the Pod about the rows it shows; every side answers from its own catalog. This
// keeps what was answered, says what to ask next, and turns it into the marks a row shows.
// Nothing here is guessed: a seat with no answer is "unknown", and is shown as that.
import type { AvailabilityState, Participant, ParticipantId, PodView, ProviderRef, Track, WhoHas } from "./pod";

/** Most tracks one question carries, as the protocol allows (orca_protocol::ASK_MOST). */
export const ASK_MOST = 10;

/** What one person's service has for a track. */
export type Has = "yes" | "other" | "no" | "unknown";

/** The answers so far: by track, then by seat. */
export type Known = Readonly<Record<string, Readonly<Record<number, Has>>>>;

/** One person on a row. */
export interface Mark {
  id: ParticipantId;
  name: string;
  hue: number;
  picture: string | null;
  has: Has;
}

/** What the Add tracks panel is given to show who has a row's track. */
export interface WhoIsThere {
  /** Everyone in the Pod, this side included. */
  people: readonly Participant[];
  /** The seat this side holds. */
  you: ParticipantId;
  /** What the Pod's state says about this side's question. */
  answers: WhoHas | null;
  /** A person's picture as an image address, or null. */
  picture: (of: ParticipantId) => string | null;
}

/** The name a track goes by here: the first id it carries. Null for one without an id. */
export function refKey(track: Pick<Track, "refs"> | { refs: readonly ProviderRef[] }): string | null {
  const first = track.refs[0];
  return first === undefined ? null : `${first.provider}:${first.id}`;
}

function hasOf(state: AvailabilityState): Has {
  if (state === "matched") return "yes";
  if (state === "alternative") return "other";
  if (state === "unavailable") return "no";
  return "unknown";
}

/**
 * Takes in what the Pod's state says about this side's question. An answer of "not known"
 * changes nothing that was known. Returns the same object when nothing new came.
 */
export function merge(known: Known, state: WhoHas | null | undefined): Known {
  if (state === null || state === undefined) return known;
  let next: Record<string, Record<number, Has>> | null = null;
  state.tracks.forEach((ref, at) => {
    if (ref === null) return;
    const key = `${ref.provider}:${ref.id}`;
    for (const answer of state.answers) {
      const has = hasOf(answer.found[at] ?? "pending");
      if (has === "unknown" || known[key]?.[answer.who] === has) continue;
      next ??= { ...known } as Record<string, Record<number, Has>>;
      next[key] = { ...next[key], [answer.who]: has };
    }
  });
  return next ?? known;
}

/** Drops what a seat answered: somebody else sits there now, or their service changed. */
export function forget(known: Known, who: ParticipantId): Known {
  const next: Record<string, Record<number, Has>> = {};
  for (const [key, seats] of Object.entries(known)) {
    const rest = { ...seats };
    delete rest[who];
    next[key] = rest;
  }
  return next;
}

/**
 * The tracks to ask about next: those on show that lack an answer from somebody in the Pod,
 * and were not asked about a moment ago (`recent`, by `refKey`). At most ASK_MOST, in the
 * order they are shown.
 */
export function wanted(
  shown: readonly Track[],
  known: Known,
  seats: readonly ParticipantId[],
  recent: ReadonlySet<string>,
): Track[] {
  const out: Track[] = [];
  const taken = new Set<string>();
  for (const track of shown) {
    const key = refKey(track);
    if (key === null || taken.has(key) || recent.has(key)) continue;
    if (seats.every((seat) => known[key]?.[seat] !== undefined)) continue;
    taken.add(key);
    out.push(track);
    if (out.length === ASK_MOST) break;
  }
  return out;
}

/** Tells one seat from whoever sat there before: the answers of one are not the other's. */
export function seatSign(person: Participant): string {
  return `${person.provider}\n${person.orca_id ?? ""}\n${person.name}`;
}

/** The marks of one row: everyone in the Pod in the order of the seats, this side first. */
export function marksOf(
  track: Track,
  known: Known,
  people: readonly Participant[],
  you: ParticipantId,
  picture: (of: ParticipantId) => string | null,
): Mark[] {
  const key = refKey(track);
  const seats = key === null ? undefined : known[key];
  return [...people]
    .sort((a, b) => Number(b.id === you) - Number(a.id === you) || a.id - b.id)
    .map((person) => ({
      id: person.id,
      name: person.name,
      hue: person.avatar.hue,
      picture: picture(person.id),
      has: seats?.[person.id] ?? "unknown",
    }));
}

/** Whether rows show marks at all: this side can ask, and somebody else is there to answer. */
export function asks(view: Pick<PodView, "can_ask" | "host" | "guests" | "stage">): boolean {
  return view.can_ask === true && view.stage !== "over" && view.guests.length > 0 && view.host !== null;
}

/** The words of the kinds of answer, as strings/pod.ts has them. */
export interface HasWords {
  you: string;
  available: (names: string) => string;
  other: (names: string) => string;
  unavailable: (names: string) => string;
  unknown: (names: string) => string;
}

/** A row's marks in words, for the pointer's tip and the screen reader. */
export function saysOf(marks: readonly Mark[], you: ParticipantId, words: HasWords): string {
  const names = (has: Has): string =>
    listOf(marks.filter((mark) => mark.has === has).map((mark) => (mark.id === you ? words.you : mark.name)));
  const parts: string[] = [];
  const say = (has: Has, sentence: (names: string) => string): void => {
    const who = names(has);
    if (who !== "") parts.push(sentence(who));
  };
  say("yes", words.available);
  say("other", words.other);
  say("no", words.unavailable);
  say("unknown", words.unknown);
  return parts.join(" ");
}

function listOf(names: string[]): string {
  if (names.length <= 1) return names[0] ?? "";
  return `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}
