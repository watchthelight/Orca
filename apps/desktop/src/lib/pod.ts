// <wtl> project: orca | file: apps/desktop/src/lib/pod.ts | author: watchthelight </wtl>
// A Pod as the shell reports it. The shapes are the engine's (`crates/engine/src/view.rs` and
// `command.rs`), written out as it serializes them. The files in fixtures/pod/ are views a real
// engine produced, and the design laboratory draws from them.

export type Provider =
  | "spotify"
  | "tidal"
  | "youtube_music"
  | "qobuz"
  | "apple_music"
  | "soundcloud"
  | "simulated"
  | "none"
  | "other";
/** 0 is the host, 1 the first guest, 2 the second (docs/decisions/0013-three-person-pods.md). */
/** A seat: 0 is the host's, 1 to 7 the guests' (docs/decisions/0019-eight-person-pods.md). */
export type ParticipantId = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7;

/** How many people a Pod holds, the host included. The engine's `orca_protocol::SEATS`. */
export const SEATS = 8;

/** From this many people on, the row of people shows pictures only (pod/People.svelte). */
export const CROWDED_FROM = 4;

/** Whether every guest seat is taken. */
export function podIsFull(guests: readonly unknown[]): boolean {
  return guests.length >= SEATS - 1;
}
export type Role = "host" | "guest";
export type Stage = "connecting" | "waiting" | "open" | "away" | "over";
export type Presence = "here" | "reconnecting" | "gone";
export type PlayState = "idle" | "preparing" | "playing" | "paused";
export type PlayerState = "absent" | "idle" | "loading" | "playing" | "paused" | "error" | "other";
export type RepeatMode = "off" | "track" | "queue";
export type Readiness = "waiting" | "ready" | "failed";
export type LoadFailure = "unavailable" | "player" | "timeout" | "mismatch" | "independent" | "other";
export type FollowMode = "following" | "independent" | "other";
export type LockState =
  | "idle"
  | "acquiring"
  | "locked"
  | "correcting"
  | "cooldown"
  | "stabilizing"
  | "holding"
  | "other";
export type Lookup = "looking" | "ready" | "offered" | "unavailable";
export type AvailabilityState = "pending" | "matched" | "alternative" | "unavailable" | "other";
export type EndReason = "host_ended" | "host_quit" | "removed" | "other";
export type RefuseReason =
  | "full"
  | "busy"
  | "invitation"
  | "declined"
  | "no_answer"
  | "version"
  | "closed"
  | "expired"
  | "other";
export type DialFailure =
  | "unreachable"
  | "no_shared_relay"
  | "timeout"
  | "code_rejected"
  | "refused"
  | "local";
export type RejectReason =
  | "not_allowed"
  | "gone"
  | "anchor_gone"
  | "full"
  | "stale"
  | "invalid"
  | "too_fast"
  | "other";
export type InviteNotice =
  | "code_expired"
  | "code_burned"
  | "revoked"
  | "link_expired"
  | "busy"
  | "failed";

export interface Avatar {
  hue: number;
}

export interface Participant {
  id: ParticipantId;
  name: string;
  avatar: Avatar;
  provider: Provider;
  caps: string[];
  presence: Presence;
  /** Their Orca id, when they use friends (docs/decisions/0014). */
  orca_id?: string;
}

export interface ProviderRef {
  provider: Provider;
  id: string;
}

export interface Track {
  isrc: string | null;
  title: string;
  artists: string[];
  album: string | null;
  version: string | null;
  duration_ms: number;
  explicit: boolean | null;
  year: number | null;
  refs: ProviderRef[];
  /** The cover the adding side shows, sent along so the others show it at once (1.5.2). */
  artwork?: string | null;
}

/** One value per seat, by seat number: the host, then the seven guest seats (lib/pod.ts SEATS). */
export type PerPeer<T> = [T, T, T, T, T, T, T, T];

export interface Availability {
  state: AvailabilityState;
  confidence: number | null;
}

export interface OtherRecording {
  title: string;
  artists: string[];
  version: string | null;
  duration_ms: number;
}

/** What this side alone knows about a queue item. */
export interface Mine {
  lookup: Lookup;
  by_hand: boolean;
  other: OtherRecording | null;
  /** Address of the cover on the service's image host. */
  artwork: string | null;
  /** The track's id in this side's catalog, once it is found. */
  id?: string | null;
}

export interface Item {
  id: string;
  added_by: ParticipantId;
  track: Track;
  availability: PerPeer<Availability>;
  mine: Mine;
  /** A note from whoever added it, shown when it starts (protocol minor 4, Orca 2.1). */
  note?: string | null;
  /** Who reacted to it, and how (minor 4). */
  reactions?: Reacted[];
}

/** The four reactions, in the order the interface shows them. */
export const REACTIONS = ["love", "fire", "laugh", "wow"] as const;
export type Reaction = (typeof REACTIONS)[number];

/** One line of the Pod's chat (crates/session/src/chat.rs). */
export interface ChatLine {
  n: number;
  who: ParticipantId;
  text: string;
  at: number;
}

export interface Reacted {
  who: ParticipantId;
  reaction: Reaction;
}

/** Whether this Pod can react and carry notes: both sides speak minor 4. The host always can;
 *  its older guests simply do not see them. */
export function reactionsOn(view: PodView): boolean {
  return view.reactions === true;
}

export interface Queue {
  rev: number;
  repeat: RepeatMode;
  history: Item[];
  current: Item | null;
  upcoming: Item[];
  upcoming_ms: number;
  /** How many changes this side asked for are drawn into this queue without the host's
   *  answer. At 0 the queue is the host's own. A host has none. */
  unanswered: number;
}

export interface Timeline {
  generation: number;
  item: string | null;
  state: PlayState;
  position_ms: number;
  at: number;
}

export interface Playback {
  timeline: Timeline;
  duration_ms: number;
  readiness: PerPeer<Readiness>;
  /** Why this side's player does not hold the current item. */
  failure: LoadFailure | null;
}

export interface Showing {
  title: string;
  artists: string[];
}

export interface PlayerView {
  provider: Provider;
  state: PlayerState;
  caps: string[];
  follow: FollowMode;
  preview: boolean;
  parked: boolean;
  volume: number | null;
  /** Held muted on this computer by the listener. The player goes on playing in time. */
  muted: boolean;
  showing: Showing | null;
}

export interface Invitation {
  link: string | null;
  code: string | null;
  code_until_ms: number | null;
  notice: InviteNotice | null;
}

export interface Asking {
  name: string;
  avatar: Avatar;
  provider: Provider;
  match_number: number;
  until_ms: number;
}

export type Over =
  | { kind: "ended"; reason: EndReason }
  | { kind: "refused"; reason: RefuseReason }
  | { kind: "left" }
  | { kind: "host_lost" }
  | { kind: "unanswered" }
  | { kind: "violation" }
  | { kind: "unreachable"; reason: DialFailure };

export interface Permissions {
  queue: boolean;
  playback: boolean;
}

export interface PodView {
  /** The engine's clock when this was made, in milliseconds. */
  now_ms: number;
  /** Where the Pod was in the current item at `now_ms`. */
  position_ms: number;
  role: Role;
  stage: Stage;
  over: Over | null;
  pod: string | null;
  host: Participant | null;
  /** The guests in the order of their seats, seven at most. */
  guests: Participant[];
  /** The seat this side holds. */
  you: ParticipantId;
  /** Whether this side may react and add notes (Orca 2.1): the host, or a guest of a 2.1 host. */
  reactions?: boolean;
  /** Whether this side may use the Pod's chat: the host, or a guest of a 2.1.2 host. */
  chat_on?: boolean;
  /** The Pod's chat as this side heard it, oldest first (2.1). In memory only. */
  chat?: ChatLine[];
  /**
   * Whose player plays an advertisement now (YouTube Music without Premium), which the Pod
   * waits for. Absent from a version before 2.2.
   */
  adverts?: ParticipantId[];
  /**
   * Whether this side can ask who has a track before it is queued (2.5): the host, or a guest
   * of a host that speaks protocol minor 7.
   */
  can_ask?: boolean;
  /** This side's open question about tracks that are not queued, and the answers so far. */
  who_has?: WhoHas | null;
  /**
   * Whether this side can offer the Pod to a guest, who becomes its host on saying yes (2.5.5,
   * protocol minor 8), and what stands in the way: "no" for a guest or a host alone,
   * "needs_update" when somebody runs an Orca before 2.5.5, "unsupported" for a build that
   * cannot go on as a guest.
   */
  can_offer?: "yes" | "no" | "needs_update" | "unsupported";
  /** Whether this side could take the Pod over when the host offers it. */
  can_host?: boolean;
  /** The guest the host offers the Pod to, if any. */
  offer?: ParticipantId | null;
  /** How the last offer of the Pod came out, for as long as this side is in the Pod. */
  offer_past?: OfferPast | null;
  invitation: Invitation | null;
  asking: Asking | null;
  match_number: number | null;
  away_until_ms: number | null;
  permissions: Permissions;
  confirm_everyone: boolean;
  queue: Queue;
  playback: Playback;
  player: PlayerView;
  /** The pictures people chose, host first. Someone without one is not listed. */
  pictures?: PictureView[];
}

/** A question about tracks that are not queued (2.5), and who answered what. */
export interface WhoHas {
  /** The tracks asked about, each by the first id it carries. */
  tracks: (ProviderRef | null)[];
  /** One state per track, in the same order. `pending` means the side could not tell. */
  answers: { who: ParticipantId; found: AvailabilityState[] }[];
}

export interface PictureView {
  of: ParticipantId;
  /** A WebP file in standard base64. */
  webp_base64: string;
}

export interface Tuning {
  clock_interval_ms: number;
  clock_window: number;
  observe_interval_ms: number;
  deadband_ms: number;
  threshold_ms: number;
  cooldown_ms: number;
  start_lead_ms: number;
  corrections_per_minute: number;
  offset_ms: number;
}

export interface Limit {
  least: number;
  most: number;
  step: number;
}

export interface Presets {
  balanced: Tuning;
  precision: Tuning;
  smooth: Tuning;
  limits: Record<keyof Tuning, Limit>;
}

export type PresetName = "balanced" | "precision" | "smooth" | "custom";

export type PathKind = "direct" | "local" | "relayed" | "unavailable";

export interface FollowView {
  follow: FollowMode;
  player: PlayerState;
  generation: number;
  position_ms: number | null;
  position_age_ms: number | null;
  /** The player's reported position minus the timeline's, in milliseconds. */
  error_ms: number | null;
  lock: LockState;
  corrections: number;
  last_correction_ago_ms: number | null;
  limited: boolean;
  play_latency_ms: number;
  seek_lead_ms: number;
  load_ms: number | null;
}

/** One guest's last report about itself. */
export interface SeatStatus {
  who: ParticipantId;
  status: PeerStatus;
}

export interface PeerStatus {
  follow: FollowMode;
  player: PlayerState;
  position_ms: number | null;
  error_ms: number | null;
  lock: LockState;
  corrections: number;
  offset_us: number | null;
  uncertainty_us: number | null;
  rtt_us: number | null;
  drift_ppb: number | null;
}

export interface Telemetry {
  now_ms: number;
  expected_ms: number;
  role: Role;
  protocol_major: number;
  protocol_minor: number | null;
  path: { kind: PathKind; rtt_us: number | null } | null;
  /** Guest only: the host is the clock everything is measured against. */
  clock: {
    offset_us: number;
    uncertainty_us: number;
    rtt_us: number;
    drift_ppb: number | null;
    age_us: number;
    stale: boolean;
  } | null;
  pings: {
    sent: number;
    accepted: number;
    lost: number;
    rejected: number;
    resets: number;
    rtt_min_us: number | null;
    rtt_median_us: number | null;
    rtt_max_us: number | null;
    rtt_last_us: number | null;
    jitter_us: number | null;
  } | null;
  mine: FollowView;
  theirs: PeerStatus | null;
  /** Host: every guest's last report, by seat. Empty on a guest's side. */
  others?: SeatStatus[];
  tuning: Tuning;
  unknown_messages: number;
  refetches: number;
  relay_ignored: boolean;
  history: { at_ms: number; what: string }[];
}

export type Place =
  | { at: "next" }
  | { at: "end" }
  | { at: "after"; item: string }
  | { at: "before"; item: string }
  | { at: "between"; after: string; before: string };

export type Command =
  | { do: "add"; tracks: Track[]; place: Place; note?: string | null }
  | { do: "react"; item: string; reaction: Reaction; on: boolean }
  | { do: "chat"; text: string }
  /** Asks who in the Pod has these tracks (2.5), ten at most. No tracks takes the question back. */
  | { do: "ask"; tracks: Track[] }
  | { do: "move"; item: string; place: Place }
  | { do: "remove"; item: string }
  | { do: "clear" }
  | { do: "shuffle" }
  | { do: "balance" }
  | { do: "repeat"; mode: RepeatMode }
  | { do: "play" }
  | { do: "pause" }
  | { do: "seek"; position_ms: number }
  | { do: "next" }
  | { do: "previous" }
  | { do: "jump"; item: string }
  | { do: "resync" }
  | { do: "reset_clock" }
  | { do: "set_picture"; image: number[] | null }
  | { do: "tuning"; tuning: Tuning }
  | { do: "follow"; on: boolean }
  | { do: "answer"; admit: boolean }
  | { do: "permissions"; permissions: Permissions }
  | { do: "confirm_everyone"; on: boolean }
  | { do: "remove_guest"; who: number }
  /** Host: offer the Pod to a guest, or take the offer back with null (2.5.5). */
  | { do: "offer_host"; to: number | null }
  /** Guest: yes or no to the host's offer. On a yes this side starts to host. */
  | { do: "answer_offer"; accept: boolean }
  | { do: "new_link" }
  | { do: "new_code" }
  | { do: "cancel_invitations" }
  | { do: "leave" }
  | { do: "volume"; level: number }
  | { do: "mute"; muted: boolean }
  /** The name this side is shown by, in the Pod that runs now (engine `Command::Rename`). */
  | { do: "rename"; name: string }
  | { do: "accept_alternative"; item: string }
  | { do: "attach"; item: string; link: ProviderRef };

/** Why the engine did not carry a command out. */
export type Refusal =
  | { kind: "rejected"; reason: RejectReason }
  | { kind: "host_only" }
  | { kind: "guest_only" }
  | { kind: "over" }
  | { kind: "invalid"; what: string }
  | { kind: "no_item" }
  | { kind: "wrong_service" }
  | { kind: "no_alternative" }
  | { kind: "nobody_asking" }
  | { kind: "invitation"; what: string }
  | { kind: "nothing_current" }
  | { kind: "no_such_track" }
  | { kind: "busy" }
  | { kind: "player"; what: string }
  | { kind: "no_offer" }
  | { kind: "hosting"; what: string };

/** How an offer of the Pod came out (engine `OfferPast`). */
export interface OfferPast {
  /** Counts the offers this side saw end, so a new one is told from the last. */
  n: number;
  /** The name of the guest the Pod was offered to. */
  name: string;
  /** Whether that guest is this side. */
  yours: boolean;
  outcome: "declined" | "no_answer" | "withdrawn" | "left" | "failed" | "moved";
}

/** Why a Pod could not be created or joined. */
export type StartFailure =
  | { kind: "busy" }
  | { kind: "invitation" }
  | { kind: "link_gone" }
  | { kind: "name" }
  | { kind: "player"; detail: string }
  | { kind: "network"; detail: string };

/** Why a search or a pasted link gave nothing. */
export type FindFailure =
  | { kind: "no_pod" }
  | { kind: "no_catalog" }
  | { kind: "not_a_link" }
  | { kind: "no_such_track" }
  | { kind: "refused" }
  | { kind: "failed"; detail: string };

export interface Hit {
  track: Track;
  artwork: string | null;
}

export interface Linked {
  link: ProviderRef;
  found: Hit | null;
}

/** What this side can look things up in. */
export interface Reach {
  provider: Provider;
  /** The service whose catalog a search asks, or null when there is none. */
  search: Provider | null;
  /** Whether tracks the other side adds are looked up for this side's player. */
  lookup: boolean;
}

/** Whether a failure the shell sent carries one of the given kinds. */
export function hasKind<T extends { kind: string }>(value: unknown): value is T {
  return typeof value === "object" && value !== null && typeof (value as T).kind === "string";
}

/** Everyone in the Pod, host first, then the guests in the order of their seats. */
export function people(view: Pick<PodView, "host" | "guests">): Participant[] {
  return view.host === null ? [...view.guests] : [view.host, ...view.guests];
}

/** The person in a seat, or null when the seat is empty. */
export function seat(
  view: Pick<PodView, "host" | "guests">,
  id: ParticipantId,
): Participant | null {
  return people(view).find((person) => person.id === id) ?? null;
}

export function mine<T>(view: Pick<PodView, "you">, all: PerPeer<T>): T {
  return all[view.you];
}

/** The values of the other people in the Pod, in the order of their seats. */
export function theirs<T>(view: Pick<PodView, "you" | "host" | "guests">, all: PerPeer<T>): T[] {
  return others(view).map((person) => all[person.id]);
}

export function me(view: PodView): Participant | null {
  return seat(view, view.you);
}

/** The other people in the Pod, in the order of their seats. */
export function others(view: Pick<PodView, "you" | "host" | "guests">): Participant[] {
  return people(view).filter((person) => person.id !== view.you);
}

/** The picture of one of the two, as an image address, or null when they chose none. */
export function pictureOf(view: Pick<PodView, "pictures">, of: ParticipantId): string | null {
  const found = view.pictures?.find((picture) => picture.of === of);
  return found === undefined ? null : `data:image/webp;base64,${found.webp_base64}`;
}

/** Someone else in the Pod: the host for a guest, the first guest for the host. */
export function friend(view: PodView): Participant | null {
  return others(view)[0] ?? null;
}

/** May this side change the queue? The host always may. */
export function mayQueue(view: PodView): boolean {
  return view.role === "host" || view.permissions.queue;
}

/** May this side steer playback? The host always may. */
export function mayPlay(view: PodView): boolean {
  return view.role === "host" || view.permissions.playback;
}

/**
 * Where the Pod is in its current item `elapsed_ms` after the view arrived. The engine sends a
 * position with every view and a new view at least once a second while it plays, so the page
 * only carries the position forward in between.
 */
export function positionAfter(view: PodView, elapsed_ms: number): number {
  const length = view.playback.duration_ms;
  if (view.queue.current === null) return 0;
  const running = view.playback.timeline.state === "playing";
  const at = view.position_ms + (running ? Math.max(0, elapsed_ms) : 0);
  return length > 0 ? Math.min(at, length) : at;
}

/** 102000 as "1:42", and an hour or more as "1:02:03". */
export function clock(ms: number): string {
  const whole = Math.max(0, Math.floor(ms / 1000));
  const seconds = String(whole % 60).padStart(2, "0");
  const minutes = Math.floor(whole / 60) % 60;
  const hours = Math.floor(whole / 3600);
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, "0")}:${seconds}`
    : `${minutes}:${seconds}`;
}

/** Whole minutes, rounded, at least one for anything that plays at all. */
export function minutes(ms: number): number {
  return ms <= 0 ? 0 : Math.max(1, Math.round(ms / 60000));
}

/** The letter an avatar shows. */
export function initial(name: string): string {
  const first = Array.from(name.trim())[0];
  return first === undefined ? "" : first.toLocaleUpperCase();
}

/** The four digits both sides compare, with their leading zeros. */
export function matchDigits(number: number): string {
  return String(number).padStart(4, "0");
}

/** Which named set these values are. The hand-set shift belongs to no preset. */
export function presetOf(tuning: Tuning, presets: Presets): PresetName {
  const names = ["balanced", "precision", "smooth"] as const;
  for (const name of names) {
    const preset = presets[name];
    const same = (Object.keys(preset) as (keyof Tuning)[]).every(
      (key) => key === "offset_ms" || preset[key] === tuning[key],
    );
    if (same) return name;
  }
  return "custom";
}

/** The item with this id, wherever it is in the queue. */
export function itemOf(queue: Queue, id: string): Item | null {
  if (queue.current?.id === id) return queue.current;
  return queue.upcoming.find((item) => item.id === id) ?? null;
}

/** A stable name for a recording, for telling one artwork request from the next. */
export function recordingKey(item: Item): string {
  return `${item.id}`;
}

/** The last report of someone else in the Pod: each guest's on the host's side, the host's on a
 * guest's. Null when they have not sent one. */
export function reportOf(
  view: Pick<PodView, "role">,
  telemetry: Pick<Telemetry, "theirs" | "others">,
  id: ParticipantId,
): PeerStatus | null {
  if (view.role === "guest") return id === 0 ? telemetry.theirs : null;
  return telemetry.others?.find((seat) => seat.who === id)?.status ?? (id === 1 ? telemetry.theirs : null);
}

/** What stands beside the track: the queue, the search for tracks, the sync panel, the phone. */
export type Panel = "queue" | "add" | "sync" | "control" | "chat";

/**
 * The panel that may stay open for this view. Somebody who may no longer change the queue has
 * no search to look at. The phone panel is everybody's, host and guest: what a guest's phone
 * may do is the Pod's to decide (the host's locks), not this screen's.
 */
export function panelFor(panel: Panel, view: Pick<PodView, "role" | "permissions">): Panel {
  if (panel === "add" && view.role === "guest" && !view.permissions.queue) return "queue";
  return panel;
}
