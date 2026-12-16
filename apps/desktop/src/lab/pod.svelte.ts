// <wtl> project: orca | file: apps/desktop/src/lab/pod.svelte.ts | author: watchthelight </wtl>
// A Pod for the design laboratory. Its views are ones a real engine made (fixtures/pod/,
// written by the engine's `views` example). What the screens ask for is carried out on a copy
// here, far enough that each state can be looked at and moved through by hand. There is no
// engine, no player and no network behind it, and nothing it shows is measured.
import {
  positionAfter,
  type Command,
  type FindFailure,
  type Hit,
  type Item,
  type Linked,
  type ParticipantId,
  type Place,
  type PodView,
  type Presets,
  type Reach,
  type Refusal,
  type Telemetry,
  type Track,
} from "../lib/pod";
import type { PodLink } from "../lib/session.svelte";

const files = import.meta.glob("../../fixtures/pod/*.json", { eager: true, import: "default" });

function fixture<T>(name: string): T {
  const found = files[`../../fixtures/pod/${name}.json`];
  if (found === undefined) throw new Error(`fixtures/pod has no ${name}.json`);
  return structuredClone(found) as T;
}

function made(id: string, title: string, artist: string, seconds: number): Track {
  return {
    isrc: null,
    title,
    artists: [artist],
    album: null,
    version: null,
    duration_ms: seconds * 1000,
    explicit: null,
    year: null,
    refs: [{ provider: "simulated", id }],
  };
}

/** The simulated catalog of the engine's example, and six more for a long queue. */
const catalog: readonly Track[] = [
  made("sim-1", "A distant horizon", "Northern Lights", 258),
  made("sim-2", "Blue hour", "Stillwater", 222),
  made("sim-3", "Weightless", "Halcyon", 246),
  made("sim-4", "Night drive", "Afterglow", 318),
  made("sim-5", "Low tide", "Stillwater", 185),
  made("sim-6", "Paper lanterns", "Halcyon", 168),
  made("lab-1", "First light", "Northern Lights", 204),
  made("lab-2", "Salt air", "Stillwater", 231),
  made("lab-3", "Slow orbit", "Halcyon", 276),
  made("lab-4", "Overpass", "Afterglow", 193),
  made("lab-5", "Undertow", "Stillwater", 249),
  made("lab-6", "Quiet machines", "Halcyon", 262),
];

/** Which track stands for which kind of cover (lab/art). */
const byCover: Record<string, string> = {
  muted: "A distant horizon",
  dark: "Blue hour",
  bright: "Weightless",
  saturated: "Night drive",
  mono: "Low tide",
  warm: "Paper lanterns",
};

interface State {
  view: string;
  telemetry?: string;
  face?: "invite";
  panel?: "add" | "sync";
}

const states: Record<string, State> = {
  hosting: { view: "host-waiting", face: "invite" },
  asking: { view: "host-asking", face: "invite" },
  connecting: { view: "guest-connecting" },
  waiting: { view: "guest-waiting" },
  "pod-empty": { view: "open-empty", telemetry: "telemetry-idle" },
  playing: { view: "playing", telemetry: "telemetry-host" },
  "playing-guest": { view: "playing-guest", telemetry: "telemetry-guest" },
  paused: { view: "paused", telemetry: "telemetry-host" },
  away: { view: "away", telemetry: "telemetry-host" },
  "away-guest": { view: "away-guest", telemetry: "telemetry-guest" },
  add: { view: "playing", telemetry: "telemetry-host", panel: "add" },
  sync: { view: "playing", telemetry: "telemetry-host", panel: "sync" },
  "sync-guest": { view: "playing-guest", telemetry: "telemetry-guest", panel: "sync" },
  "over-left": { view: "over-left" },
  "over-ended": { view: "over-ended" },
  "over-unreachable": { view: "over-unreachable" },
};

export function isPodState(name: string): boolean {
  return Object.hasOwn(states, name);
}

let items = 0;

function itemFor(track: Track, by: ParticipantId): Item {
  items += 1;
  const matched = { state: "matched", confidence: 100 } as const;
  return {
    id: `lab-item-${items}`,
    added_by: by,
    track,
    availability: [matched, matched, matched, matched, matched, matched, matched, matched],
    mine: { lookup: "ready", by_hand: false, other: null, artwork: null },
  };
}

function length(list: readonly Item[]): number {
  return list.reduce((sum, item) => sum + item.track.duration_ms, 0);
}

/** The view with another list of what comes next. */
function queued(view: PodView, upcoming: Item[]): PodView {
  const queue = { ...view.queue, rev: view.queue.rev + 1, upcoming, upcoming_ms: length(upcoming) };
  return { ...view, queue };
}

/** The view with `item` put on from its start, or with nothing on. */
function put(view: PodView, item: Item | null, history: Item[], upcoming: Item[]): PodView {
  const state = item === null ? "idle" : "playing";
  return {
    ...view,
    position_ms: 0,
    queue: {
      ...view.queue,
      rev: view.queue.rev + 1,
      history,
      current: item,
      upcoming,
      upcoming_ms: length(upcoming),
    },
    playback: {
      ...view.playback,
      duration_ms: item?.track.duration_ms ?? 0,
      failure: null,
      timeline: {
        ...view.playback.timeline,
        generation: view.playback.timeline.generation + 1,
        item: item?.id ?? null,
        state,
        position_ms: 0,
      },
    },
    player: {
      ...view.player,
      state,
      showing: item === null ? null : { title: item.track.title, artists: item.track.artists },
    },
  };
}

function indexFor(upcoming: readonly Item[], place: Place): number {
  const at = (id: string): number => upcoming.findIndex((item) => item.id === id);
  switch (place.at) {
    case "next":
      return 0;
    case "end":
      return upcoming.length;
    case "after":
      return at(place.item) + 1;
    case "before":
      return at(place.item) < 0 ? upcoming.length : at(place.item);
    case "between":
      return at(place.before) < 0 ? at(place.after) + 1 : at(place.before);
  }
}

/** The commands that change the queue, which a guest may only send while the host lets it. */
const QUEUE_COMMANDS: ReadonlySet<Command["do"]> = new Set([
  "add",
  "move",
  "remove",
  "clear",
  "shuffle",
  "repeat",
]);

/** The view with rows that are already made put in at a place. */
function withAdded(view: PodView, added: readonly Item[], place: Place): PodView {
  const { queue } = view;
  const upcoming = [...queue.upcoming];
  upcoming.splice(indexFor(upcoming, place), 0, ...added);
  if (queue.current !== null) return queued(view, upcoming);
  const [first, ...rest] = upcoming;
  return put(view, first ?? null, queue.history, rest);
}

/** The changes the engine of a guest draws into its view before the host has answered
 *  (crates/session/src/guest.rs, `drawn`). A shuffle is not one of them. */
const DRAWN: ReadonlySet<Command["do"]> = new Set(["add", "move", "remove", "clear", "repeat"]);

/** How long after the one the other of an answer and its view reaches the page, with
 *  `ahead`, in milliseconds. */
const APART_MS = 60;

/** What a command would leave behind, as far as the laboratory plays along. `by` is who asked. */
function carry(view: PodView, command: Command, by?: ParticipantId): PodView {
  const { queue } = view;
  const me: ParticipantId = by ?? (view.role === "host" ? 0 : 1);
  const past = queue.current === null ? queue.history : [...queue.history, queue.current];
  switch (command.do) {
    case "play":
    case "pause": {
      if (queue.current === null) return view;
      const state = command.do === "play" ? "playing" : "paused";
      return {
        ...view,
        playback: { ...view.playback, timeline: { ...view.playback.timeline, state } },
        player: { ...view.player, state },
      };
    }
    case "seek":
      return { ...view, position_ms: command.position_ms };
    case "next": {
      const [first, ...rest] = queue.upcoming;
      return put(view, first ?? null, past, rest);
    }
    case "previous": {
      const last = queue.history.at(-1);
      if (last === undefined || queue.current === null) return { ...view, position_ms: 0 };
      return put(view, last, queue.history.slice(0, -1), [queue.current, ...queue.upcoming]);
    }
    case "jump": {
      const at = queue.upcoming.findIndex((item) => item.id === command.item);
      const wanted = queue.upcoming[at];
      if (wanted === undefined) return view;
      return put(view, wanted, [...past, ...queue.upcoming.slice(0, at)], queue.upcoming.slice(at + 1));
    }
    case "add":
      return withAdded(
        view,
        command.tracks.map((track, at) => ({
          ...itemFor(track, me),
          note: at === 0 ? (command.note ?? null) : null,
        })),
        command.place,
      );
    case "offer_host":
      // The host offers the Pod to a guest, or takes the offer back (2.5.5). Nobody answers
      // in the laboratory: the offer stands until it is taken back.
      return { ...view, offer: command.to as ParticipantId | null };
    case "answer_offer": {
      // This side was offered the Pod. A no ends the offer. A yes makes this side the host:
      // the two swap seats, as the engine does it.
      if (view.offer === null || view.offer === undefined || view.host === null) return view;
      const n = (view.offer_past?.n ?? 0) + 1;
      const mine = view.guests.find((guest) => guest.id === view.you);
      if (!command.accept || mine === undefined) {
        const past = { n, name: mine?.name ?? "", yours: true, outcome: "declined" as const };
        return { ...view, offer: null, offer_past: past };
      }
      const seat = mine.id;
      const guests = view.guests.map((guest) => (guest.id === seat ? { ...view.host!, id: seat } : guest));
      return {
        ...view,
        role: "host",
        you: 0,
        host: { ...mine, id: 0 },
        guests,
        offer: null,
        can_offer: "yes",
        can_host: false,
        offer_past: { n, name: mine.name, yours: true, outcome: "moved" },
      };
    }
    case "ask":
      // Who has these tracks (2.5): the question stands at once, the answers follow (`send`).
      return {
        ...view,
        who_has:
          command.tracks.length === 0
            ? null
            : { tracks: command.tracks.map((track) => track.refs[0] ?? null), answers: [] },
      };
    case "chat": {
      // The Pod's chat (2.1): the line joins this side's copy, in memory only.
      const chat = view.chat ?? [];
      const n = (chat.at(-1)?.n ?? 0) + 1;
      return { ...view, chat: [...chat, { n, who: me, text: command.text.trim(), at: Date.now() * 1000 }] };
    }
    case "react": {
      // Reactions (2.1): give or take back this side's one on the item, wherever it stands.
      const change = (item: Item): Item => {
        if (item.id !== command.item) return item;
        const rest = (item.reactions ?? []).filter((r) => !(r.who === me && r.reaction === command.reaction));
        return { ...item, reactions: command.on ? [...rest, { who: me, reaction: command.reaction }] : rest };
      };
      return {
        ...view,
        queue: {
          ...queue,
          history: queue.history.map(change),
          current: queue.current === null ? null : change(queue.current),
          upcoming: queue.upcoming.map(change),
        },
      };
    }
    case "move": {
      const moved = queue.upcoming.find((item) => item.id === command.item);
      if (moved === undefined) return view;
      const upcoming = queue.upcoming.filter((item) => item !== moved);
      upcoming.splice(indexFor(upcoming, command.place), 0, moved);
      return queued(view, upcoming);
    }
    case "remove":
      return queued(
        view,
        queue.upcoming.filter((item) => item.id !== command.item),
      );
    case "clear":
      return queued(view, []);
    case "shuffle": {
      const upcoming = [...queue.upcoming];
      for (let at = upcoming.length - 1; at > 0; at -= 1) {
        const other = Math.floor(Math.random() * (at + 1));
        const held = upcoming[at];
        const swapped = upcoming[other];
        if (held === undefined || swapped === undefined) continue;
        upcoming[at] = swapped;
        upcoming[other] = held;
      }
      return queued(view, upcoming);
    }
    case "repeat":
      return { ...view, queue: { ...queue, rev: queue.rev + 1, repeat: command.mode } };
    case "volume":
      return { ...view, player: { ...view.player, volume: command.level } };
    case "mute":
      return { ...view, player: { ...view.player, muted: command.muted } };
    case "follow":
      return { ...view, player: { ...view.player, follow: command.on ? "following" : "independent" } };
    case "permissions":
      return { ...view, permissions: command.permissions };
    case "confirm_everyone":
      return { ...view, confirm_everyone: command.on };
    case "answer": {
      const asking = view.asking;
      if (asking === null) return view;
      if (!command.admit) return { ...view, asking: null };
      return {
        ...view,
        asking: null,
        invitation: { link: null, code: null, code_until_ms: null, notice: null },
        guests: [
          ...view.guests,
          {
            id: ([1, 2, 3, 4, 5, 6, 7] as const).find((seat) => !view.guests.some((guest) => guest.id === seat)) ?? 1,
            name: asking.name,
          avatar: asking.avatar,
          provider: asking.provider,
            caps: view.host?.caps ?? [],
            presence: "here",
          },
        ],
      };
    }
    case "remove_guest":
      return { ...view, guests: view.guests.filter((guest) => guest.id !== command.who) };
    case "leave":
      return {
        ...view,
        stage: "over",
        over: view.role === "host" ? { kind: "ended", reason: "host_ended" } : { kind: "left" },
      };
    default:
      return view;
  }
}

export interface Wishes {
  /** Which kind of cover the current track has: muted, dark, bright, saturated, mono, warm. */
  art: string | null;
  /** How many tracks come next. */
  queue: number | null;
  /** Seats whose player plays an advertisement, as `ad=1` or `ad=0,1`. */
  adverts?: readonly number[];
  /** How long the Pod takes to answer, in milliseconds, as a guest waits for its host. */
  lag?: number | null;
  /** Commands the Pod refuses, by name, as a host that decided otherwise. A name with a number
   *  after a colon, `move:2`, refuses only that one: the second move it is sent. */
  refuse?: readonly string[];
  /** Draws this side's changes to the queue into the view before the answer and counts them
   *  in `queue.unanswered`, as the engine of a guest does. A refused one falls back. Wants a
   *  `lag`. */
  ahead?: boolean;
  /** With `ahead`: whether the answer to a command reaches the page before the view that
   *  follows from it ("first") or after it. The shell promises neither order. */
  answer?: "first" | "last";
}

export class LabPod implements PodLink {
  view = $state.raw<PodView>(fixture<PodView>("playing"));
  /** The page's clock when `view` was made. */
  viewAt = $state(0);
  telemetry = $state.raw<Telemetry | null>(null);
  readonly presets = fixture<Presets>("presets");
  readonly reach: Reach = { provider: "simulated", search: "simulated", lookup: true };
  readonly face: "invite" | "player";
  readonly panel: "queue" | "add" | "sync";
  readonly #lag: number;
  readonly #refuse: ReadonlySet<string>;
  /** How many commands of each name were answered so far. */
  readonly #seen = new Map<string, number>();
  readonly #ahead: boolean;
  readonly #answerFirst: boolean;
  /** With `ahead`: the Pod as the host holds it, and when that was read. */
  #host: PodView | null = null;
  #hostAt = 0;
  /** With `ahead`: this side's changes that are drawn in without an answer, oldest first. */
  #drawn: { key: number; apply: (view: PodView) => PodView }[] = [];
  #keys = 0;

  constructor(name: string, wishes: Wishes) {
    this.#lag = Math.max(0, wishes.lag ?? 0);
    this.#refuse = new Set(wishes.refuse ?? []);
    this.#ahead = wishes.ahead === true && this.#lag > 0;
    this.#answerFirst = wishes.answer === "first";
    const state = states[name];
    if (state === undefined) throw new Error(`the laboratory has no Pod state called ${name}`);
    let view = fixture<PodView>(state.view);
    let telemetry =
      state.telemetry === undefined ? null : fixture<Telemetry>(state.telemetry);

    const wanted = catalog.find((track) => track.title === byCover[wishes.art ?? ""]);
    const current = view.queue.current;
    if (wanted !== undefined && current !== null) {
      view = {
        ...view,
        position_ms: Math.min(view.position_ms, wanted.duration_ms),
        queue: { ...view.queue, current: { ...current, track: wanted } },
        playback: { ...view.playback, duration_ms: wanted.duration_ms },
        player: { ...view.player, showing: { title: wanted.title, artists: wanted.artists } },
      };
    }
    if (wishes.queue !== null) {
      const now = view.queue.current?.track.title;
      const rest = catalog.filter((track) => track.title !== now);
      const upcoming: Item[] = [];
      for (let at = 0; at < wishes.queue && rest.length > 0; at += 1) {
        const track = rest[at % rest.length];
        if (track !== undefined) upcoming.push(itemFor(track, at % 3 === 0 ? 0 : 1));
      }
      view = queued(view, upcoming);
    }
    // A link that is down measures nothing, so what was measured before is old.
    if (telemetry !== null && (view.stage === "away" || view.guests.some((guest) => guest.presence === "reconnecting"))) {
      telemetry = {
        ...telemetry,
        path: { kind: "unavailable", rtt_us: null },
        clock: telemetry.clock === null ? null : { ...telemetry.clock, stale: true },
      };
    }

    // A Pod of 2.1 sides: reactions and notes on (lib/pod.ts, reactionsOn).
    this.view = {
      ...view,
      reactions: view.reactions ?? true,
      chat_on: view.chat_on ?? true,
      can_ask: view.can_ask ?? true,
      // The Pod can be handed to a guest (2.5.5): the host may offer, a guest may take it.
      can_offer: view.can_offer ?? (view.role === "host" && view.guests.length > 0 ? "yes" : "no"),
      can_host: view.can_host ?? view.role === "guest",
      offer: view.offer ?? null,
      offer_past: view.offer_past ?? null,
      adverts: view.adverts ?? (wishes.adverts ?? []).filter((seat): seat is ParticipantId => seat >= 0 && seat <= 7),
      // A few made-up lines of chat to look at: two people, the second with two in a row.
      chat: view.chat ?? [
        { n: 1, who: 1, text: "this one's for the drive home", at: 0 },
        { n: 2, who: 0, text: "turning it up", at: 0 },
        { n: 3, who: 0, text: "next one is yours", at: 0 },
      ],
    };
    this.viewAt = performance.now();
    if (this.#ahead) {
      this.#host = view;
      this.#hostAt = this.viewAt;
    }
    this.telemetry = telemetry;
    this.face = state.face ?? "player";
    this.panel = state.panel ?? "queue";
  }

  /** Carries a command out on the view as it stands now, as whoever asked. */
  #carry(command: Command, by?: ParticipantId): void {
    const at = performance.now();
    if (command.do === "tuning" && this.telemetry !== null) {
      this.telemetry = { ...this.telemetry, tuning: command.tuning };
    }
    if (this.#host !== null) {
      this.#host = carry(this.#hostNow(at), command, by);
      this.#show(at);
      return;
    }
    const before = { ...this.view, position_ms: positionAfter(this.view, at - this.viewAt) };
    this.view = carry(before, command, by);
    this.viewAt = at;
  }

  /** With `ahead`: the host's Pod with its position brought up to `at`. */
  #hostNow(at: number): PodView {
    const host = this.#host ?? this.view;
    const now = { ...host, position_ms: positionAfter(host, at - this.#hostAt) };
    this.#host = now;
    this.#hostAt = at;
    return now;
  }

  /** With `ahead`: shows the host's Pod with this side's unanswered changes drawn in. */
  #show(at: number): void {
    let view = this.#hostNow(at);
    for (const change of this.#drawn) view = change.apply(view);
    this.view = { ...view, queue: { ...view.queue, unanswered: this.#drawn.length } };
    this.viewAt = at;
  }

  /** What the host says to a command, decided when the command reaches it. */
  #decide(command: Command, view: PodView): Refusal | null {
    const nth = (this.#seen.get(command.do) ?? 0) + 1;
    this.#seen.set(command.do, nth);
    if (this.#refuse.has(command.do) || this.#refuse.has(`${command.do}:${nth}`)) {
      return { kind: "rejected", reason: "other" };
    }
    if (QUEUE_COMMANDS.has(command.do) && view.role === "guest" && !view.permissions.queue) {
      return { kind: "rejected", reason: "not_allowed" };
    }
    if ((command.do === "move" || command.do === "remove") &&
      !view.queue.upcoming.some((item) => item.id === command.item)) {
      return { kind: "rejected", reason: "gone" };
    }
    return null;
  }

  #answer(command: Command): Refusal | null {
    const refusal = this.#decide(command, this.view);
    if (refusal === null) this.#carry(command);
    return refusal;
  }

  /**
   * With `ahead`: the change shows at once, as asked for. When the host's answer comes it is
   * carried out on the host's Pod or dropped, and the answer and the view that follows from it
   * reach the page a moment apart, in the order the wish names.
   */
  #sendAhead(command: Command): Promise<Refusal | null> {
    const key = ++this.#keys;
    const me: ParticipantId = this.view.role === "host" ? 0 : 1;
    // Rows that are added are made once, so they keep their ids from the first view on.
    const apply =
      command.do === "add"
        ? ((added: Item[]) => (view: PodView) => withAdded(view, added, command.place))(
            command.tracks.map((track) => itemFor(track, me)),
          )
        : (view: PodView) => carry(view, command);
    if (DRAWN.has(command.do)) {
      this.#drawn = [...this.#drawn, { key, apply }];
      this.#show(performance.now());
    }
    return new Promise((resolve) => {
      setTimeout(() => {
        const at = performance.now();
        const refusal = this.#decide(command, this.#hostNow(at));
        if (refusal === null) this.#host = apply(this.#hostNow(at));
        this.#drawn = this.#drawn.filter((change) => change.key !== key);
        if (this.#answerFirst) {
          resolve(refusal);
          setTimeout(() => this.#show(performance.now()), APART_MS);
        } else {
          this.#show(at);
          setTimeout(() => resolve(refusal), APART_MS);
        }
      }, this.#lag);
    });
  }

  send(command: Command): Promise<Refusal | null> {
    if (command.do === "ask") this.#answerLater(command.tracks);
    if (this.#ahead) return this.#sendAhead(command);
    if (this.#lag === 0) return Promise.resolve(this.#answer(command));
    return new Promise((resolve) => setTimeout(() => resolve(this.#answer(command)), this.#lag));
  }

  /**
   * The made-up answers to a question about tracks, as they come since 2.5.1: track by track.
   * This side's own service has them all and says so at once. The others say what they know
   * of the first half a moment later, with "pending" for the rest, and the rest after that;
   * each answer of a seat takes the place of its last one. Which track somebody lacks follows
   * from its title and the seat, so a row always shows the same; the last seat of a Pod of
   * four or more never answers, as a side before 2.5 would not.
   */
  #answerLater(tracks: Track[]): void {
    if (tracks.length === 0) return;
    const refs = tracks.map((track) => track.refs[0] ?? null);
    const asked = JSON.stringify(refs);
    const seats = [this.view.host, ...this.view.guests].filter((person) => person !== null);
    const silent = seats.length >= 4 ? seats.at(-1)?.id : undefined;
    const weight = (title: string): number => [...title].reduce((sum, letter) => sum + letter.charCodeAt(0), 0);
    const half = Math.ceil(tracks.length / 2);
    const say = (who: ParticipantId, upTo: number): void => {
      const now = this.view.who_has;
      if (now === null || now === undefined || JSON.stringify(now.tracks) !== asked) return;
      const found = tracks.map((track, at) => {
        if (who === this.view.you) return "matched" as const;
        if (at >= upTo) return "pending" as const;
        const lot = (weight(track.title) + who * 3) % 5;
        return lot === 0 ? ("unavailable" as const) : lot === 1 ? ("alternative" as const) : ("matched" as const);
      });
      const others = now.answers.filter((answer) => answer.who !== who);
      this.view = { ...this.view, who_has: { ...now, answers: [...others, { who, found }] } };
    };
    seats.forEach((person, at) => {
      if (person.id === silent) return;
      if (person.id === this.view.you) {
        setTimeout(() => say(person.id, tracks.length), 0);
        return;
      }
      setTimeout(() => say(person.id, half), 120 * (at + 1));
      setTimeout(() => say(person.id, tracks.length), 120 * (at + 1) + 220);
    });
  }

  /** Another listener's command, carried out at once as the host's list would show it. */
  other(command: Command, by: ParticipantId): void {
    this.#carry(command, by);
  }

  /** One of the laboratory's tracks, for a script that adds as somebody else. */
  track(at: number): Track {
    const found = catalog[at % catalog.length];
    if (found === undefined) throw new Error("the laboratory's catalog is empty");
    return structuredClone(found);
  }

  search(query: string): Promise<Hit[]> {
    const wanted = query.trim().toLocaleLowerCase();
    const found = catalog.filter((track) =>
      `${track.title} ${track.artists.join(" ")}`.toLocaleLowerCase().includes(wanted),
    );
    return Promise.resolve(found.map((track) => ({ track, artwork: null })));
  }

  link(): Promise<Linked> {
    // The shell rejects with a failure of this shape, and the screens read it as one.
    const failure: FindFailure = { kind: "not_a_link" };
    return Promise.reject(failure);
  }
}
