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
    availability: [matched, matched, matched],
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
    case "add": {
      const added = command.tracks.map((track) => itemFor(track, me));
      const upcoming = [...queue.upcoming];
      upcoming.splice(indexFor(upcoming, command.place), 0, ...added);
      if (queue.current !== null) return queued(view, upcoming);
      const [first, ...rest] = upcoming;
      return put(view, first ?? null, queue.history, rest);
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
            id: view.guests.some((guest) => guest.id === 1) ? 2 : 1,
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
  /** How long the Pod takes to answer, in milliseconds, as a guest waits for its host. */
  lag?: number | null;
  /** Commands the Pod refuses, by name, as a host that decided otherwise. */
  refuse?: readonly string[];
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

  constructor(name: string, wishes: Wishes) {
    this.#lag = Math.max(0, wishes.lag ?? 0);
    this.#refuse = new Set(wishes.refuse ?? []);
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

    this.view = view;
    this.viewAt = performance.now();
    this.telemetry = telemetry;
    this.face = state.face ?? "player";
    this.panel = state.panel ?? "queue";
  }

  /** Carries a command out on the view as it stands now, as whoever asked. */
  #carry(command: Command, by?: ParticipantId): void {
    const at = performance.now();
    const before = { ...this.view, position_ms: positionAfter(this.view, at - this.viewAt) };
    if (command.do === "tuning" && this.telemetry !== null) {
      this.telemetry = { ...this.telemetry, tuning: command.tuning };
    }
    this.view = carry(before, command, by);
    this.viewAt = at;
  }

  /** What the host says to a command, decided when the command reaches it. */
  #answer(command: Command): Refusal | null {
    if (this.#refuse.has(command.do)) return { kind: "rejected", reason: "other" };
    const { view } = this;
    if (QUEUE_COMMANDS.has(command.do) && view.role === "guest" && !view.permissions.queue) {
      return { kind: "rejected", reason: "not_allowed" };
    }
    if ((command.do === "move" || command.do === "remove") &&
      !view.queue.upcoming.some((item) => item.id === command.item)) {
      return { kind: "rejected", reason: "gone" };
    }
    this.#carry(command);
    return null;
  }

  send(command: Command): Promise<Refusal | null> {
    if (this.#lag === 0) return Promise.resolve(this.#answer(command));
    return new Promise((resolve) => setTimeout(() => resolve(this.#answer(command)), this.#lag));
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
