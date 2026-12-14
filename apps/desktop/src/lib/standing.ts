// <wtl> project: orca | file: apps/desktop/src/lib/standing.ts | author: watchthelight </wtl>
// How a Pod stands, in the words on screen: what is wrong on this side, why a Pod is over, and
// the one line the compact player has room for. The screens and the compact player read the
// same rules here, so they cannot come to say different things about one Pod.
import { players } from "../strings/players";
import { pod as words } from "../strings/pod";
import {
  type LockState,
  mayPlay,
  mayQueue,
  others,
  type PodView,
  type Refusal,
  reportOf,
  type Telemetry,
} from "./pod";

/** Why playback cannot be steered from here right now, or null when it can. */
export function steerOff(view: PodView): string | null {
  if (view.queue.current === null) return words.nothingPlaying;
  if (view.stage === "away") return words.reconnecting;
  if (!mayPlay(view)) return words.playbackLocked;
  return null;
}

/** Why the queue cannot be changed from here right now, or null when it can. */
export function queueOff(view: PodView): string | null {
  if (view.stage === "away") return words.reconnecting;
  if (view.stage !== "open") return words.connecting;
  if (!mayQueue(view)) return words.queueLocked;
  return null;
}

/**
 * What a refusal says. A lock is named only when the view confirms it: the refusal by itself
 * says that the host did not allow something, not what the host has locked.
 */
export function refusalWords(view: PodView, refusal: Refusal): string {
  if (refusal.kind === "rejected" && refusal.reason === "not_allowed" && view.stage === "open") {
    const queue = !mayQueue(view);
    const playback = !mayPlay(view);
    if (queue && playback) return words.bothLocked;
    if (queue) return words.queueLocked;
    if (playback) return words.playbackLocked;
  }
  return words.refusal(refusal);
}

/** Why a queue row cannot be played now from here: that is steering playback. */
export function jumpOff(view: PodView): string | null {
  if (view.stage === "away") return words.reconnecting;
  if (view.stage !== "open") return words.connecting;
  if (!mayPlay(view)) return words.playbackLocked;
  return null;
}

const HELD: ReadonlySet<LockState> = new Set(["locked", "cooldown"]);
const SETTLING: ReadonlySet<LockState> = new Set([
  "acquiring",
  "correcting",
  "stabilizing",
  "holding",
]);

/**
 * Whether the players of everyone in the Pod are held together: "held" when this side is locked
 * and every other side is too (as far as each has said), "settling" while any is being brought
 * in, and null when there is nothing to say: nobody else here, somebody away, the connection
 * away, or a clock reading too old.
 */
export function heldTogether(view: PodView, telemetry: Telemetry | null): "held" | "settling" | null {
  if (telemetry === null || view.stage !== "open") return null;
  const rest = others(view);
  if (rest.length === 0 || rest.some((person) => person.presence !== "here")) return null;
  if (telemetry.clock?.stale === true) return null;
  const mine = telemetry.mine.lock;
  const theirs = rest.map((person) => reportOf(view, telemetry, person.id)?.lock ?? null);
  if (HELD.has(mine) && theirs.every((lock) => lock === null || HELD.has(lock))) return "held";
  if (SETTLING.has(mine) || theirs.some((lock) => lock !== null && SETTLING.has(lock))) {
    return "settling";
  }
  return null;
}
export interface Strip {
  /** The measurements, as the strip shows them. */
  text: string;
  /** The state in words, for a screen reader: in sync, syncing, or nothing. */
  lock: string;
  settled: boolean;
  stale: boolean;
}

/** The line of measurements under the controls. A part is shown when the engine has a number. */
export function stripOf(view: PodView, telemetry: Telemetry | null): Strip | null {
  if (telemetry === null) return null;
  const parts: string[] = [];
  if (telemetry.path !== null) parts.push(words.strip.path[telemetry.path.kind]);
  const rtt = telemetry.path?.rtt_us ?? telemetry.clock?.rtt_us ?? null;
  if (rtt !== null) parts.push(words.strip.rtt(rtt / 1000));
  if (telemetry.clock !== null) parts.push(words.strip.offset(telemetry.clock.offset_us / 1000));
  if (telemetry.mine.error_ms !== null) parts.push(words.strip.drift(telemetry.mine.error_ms));
  if (parts.length === 0) return null;
  const held = heldTogether(view, telemetry);
  return {
    text: parts.join(" \u00b7 "),
    lock: held === "held" ? words.inSync : held === "settling" ? words.syncing : "",
    settled: held === "held",
    stale: telemetry.clock?.stale === true,
  };
}

/** The one thing that is wrong with playback on this side, or null. */
export function troubleOf(view: PodView): string | null {
  const service = words.services[view.player.provider];
  if (view.player.state === "absent" && view.stage !== "connecting") {
    return words.playerAbsent(service);
  }
  if (view.queue.current === null) return null;
  const failure = view.playback.failure;
  if (view.player.follow === "independent" || failure === "independent") {
    return words.loadFailures.independent;
  }
  if (failure === "unavailable") return words.unavailableOn(service);
  if (failure !== null) return words.loadFailures[failure];
  if (view.player.preview) return words.preview(service);
  return null;
}

/** Why the Pod is over for this side, or null while it is not. */
export function overReason(view: PodView): string | null {
  const over = view.over;
  if (over === null) return null;
  switch (over.kind) {
    case "left":
      return view.role === "host" ? words.over.endedByYou : words.over.left;
    case "ended":
      return view.role === "host" ? words.over.endedByYou : words.over.ended[over.reason];
    case "refused":
      return words.over.refused[over.reason] ?? words.over.refused.other;
    case "unreachable":
      return words.over.unreachable[over.reason] ?? words.over.unreachable.local;
    case "host_lost":
      return words.over.host_lost;
    case "unanswered":
      return words.over.unanswered;
    case "violation":
      return words.over.violation;
  }
}

export interface Standing {
  text: string;
  /** The two players are held together, which is when the mark beside the line is filled. */
  settled: boolean;
}

/**
 * The compact player's line. The first case that fits is the one shown: the connection, then
 * somebody at the door, then this side's player, then the other person, then how well the two
 * players are held together. Without trouble it says what the tray icon says.
 */
export function standing(view: PodView, telemetry: Telemetry | null): Standing {
  const say = (text: string, settled = false): Standing => ({ text, settled });
  switch (view.stage) {
    case "connecting":
      return say(words.connecting);
    case "waiting":
      return say(words.waitingForHost);
    case "away":
      return say(words.reconnecting);
    case "over":
      return say(overReason(view) ?? words.disconnected);
    case "open":
      break;
  }
  const hosting = view.role === "host";
  if (hosting && view.asking !== null) return say(words.wantsToJoin(view.asking.name));
  const wrong = troubleOf(view);
  if (wrong !== null) return say(wrong);
  // Whoever is away is named: with two guests, one can be away while the other plays on.
  const rest = others(view);
  const named = (presence: string): string[] =>
    rest.filter((person) => person.presence === presence).map((person) => person.name);
  const away = named("reconnecting");
  if (away.length > 0) return say(words.isReconnecting(words.together(away)));
  const gone = named("gone");
  if (gone.length > 0) return say(words.isDisconnected(words.together(gone)));
  if (rest.length === 0 && hosting) return say(words.waitingForFriend);
  switch (heldTogether(view, telemetry)) {
    case "held":
      return say(words.inSync, true);
    case "settling":
      return say(words.syncing);
    default:
      return say(players.presence.connected);
  }
}
