// <wtl> project: orca | file: apps/desktop/src/lib/standing.ts | author: watchthelight </wtl>
// How a Pod stands, in the words on screen: what is wrong on this side, why a Pod is over, and
// the one line the compact player has room for. The screens and the compact player read the
// same rules here, so they cannot come to say different things about one Pod.
import { players } from "../strings/players";
import { pod as words } from "../strings/pod";
import { friend, mayPlay, type PodView, type Telemetry } from "./pod";

/** Why playback cannot be steered from here right now, or null when it can. */
export function steerOff(view: PodView): string | null {
  if (view.queue.current === null) return words.nothingPlaying;
  if (view.stage === "away") return words.reconnecting;
  if (!mayPlay(view)) return words.playbackLocked;
  return null;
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
  if (view.player.preview) return words.preview;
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
  const other = friend(view);
  if (other?.presence === "reconnecting") return say(words.reconnecting);
  if (other?.presence === "gone") return say(words.disconnected);
  if (other === null && hosting) return say(words.waitingForFriend);
  switch (telemetry?.mine.lock) {
    case "locked":
    case "cooldown":
      return say(words.inSync, true);
    case "acquiring":
    case "correcting":
    case "stabilizing":
    case "holding":
      return say(words.syncing);
    default:
      return say(players.presence.connected);
  }
}
