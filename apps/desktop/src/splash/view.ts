// <wtl> project: orca | file: apps/desktop/src/splash/view.ts | author: watchthelight </wtl>
// What the loading window shows for a given report. No DOM in here, so it is tested as plain
// data. The wording itself is in strings/startup.ts.
import { fraction, type Snapshot } from "../lib/startup";
import { failureWords, stageWords, startup as words } from "../strings/startup";

export interface SplashView {
  state: "loading" | "stalled" | "failed";
  label: string;
  /** A sentence under the bar, or null for none. */
  detail: string | null;
  canQuit: boolean;
  /** How much of the bar is filled, from 0 to 1. */
  fraction: number;
  percent: number;
  /** What a screen reader says for the bar. */
  valueText: string;
}

/** The loading window for a report from the shell. Null means no report has arrived yet. */
export function splashView(snapshot: Snapshot | null): SplashView {
  const share = fraction(snapshot);
  const bar = {
    fraction: share,
    percent: Math.round(share * 100),
    valueText:
      snapshot === null ? words.starting : words.stepsDone(snapshot.completed, snapshot.total),
  };
  const failed = snapshot?.failed ?? null;
  if (failed !== null) {
    return {
      ...bar,
      state: "failed",
      label: words.stopped,
      detail: words.failed(failureWords(failed.step), failed.detail),
      canQuit: true,
    };
  }
  const stall = snapshot?.stalled ?? null;
  if (stall === null) {
    return { ...bar, state: "loading", label: words.loading, detail: null, canQuit: false };
  }
  const waited = words.seconds(Math.round(stall.after_ms / 1000));
  return {
    ...bar,
    state: "stalled",
    label: words.stalled,
    detail: words.stalledFor(waited, stageWords(stall.stage).waitingFor),
    canQuit: true,
  };
}

/**
 * The loading window when it cannot follow startup at all. The bar keeps the last value that
 * was really reported.
 */
export function failureView(last: Snapshot | null, reason: string): SplashView {
  return {
    ...splashView(last),
    state: "failed",
    label: words.stopped,
    detail: words.lostTrack(reason),
    canQuit: true,
  };
}
