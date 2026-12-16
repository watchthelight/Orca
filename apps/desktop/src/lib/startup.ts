// <wtl> project: orca | file: apps/desktop/src/lib/startup.ts | author: watchthelight </wtl>
// Where startup stands, as the shell reports it. The shape is defined by `Snapshot` in
// crates/app/src/startup.rs. The files in fixtures/ pin it, and both sides test against them.

export interface StageReport {
  /** Which stage. The wording for each one is in strings/startup.ts. */
  id: string;
  /** Milliseconds after launch at which the stage completed. */
  done_ms: number | null;
}

export interface Stall {
  /** The first stage that is still open. */
  stage: string;
  after_ms: number;
}

export interface Failure {
  /** The step at which startup gave up. The wording for each one is in strings/startup.ts. */
  step: string;
  /** What the system said about it. */
  detail: string;
}

export interface Snapshot {
  /** Goes up with every change. */
  revision: number;
  completed: number;
  total: number;
  stages: StageReport[];
  stalled: Stall | null;
  failed: Failure | null;
  /** When the loading window reported that it had drawn. */
  splash_painted_ms: number | null;
  revealed_ms: number | null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isCount(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

function isCountOrNull(value: unknown): value is number | null {
  return value === null || isCount(value);
}

function parseStall(value: unknown): Stall | null {
  if (!isRecord(value)) return null;
  const { stage, after_ms } = value;
  if (typeof stage !== "string" || !isCount(after_ms)) return null;
  return { stage, after_ms };
}

function parseFailure(value: unknown): Failure | null {
  if (!isRecord(value)) return null;
  const { step, detail } = value;
  if (typeof step !== "string" || typeof detail !== "string") return null;
  return { step, detail };
}

/**
 * Check a report from the shell before anything is drawn from it. A report that does not have
 * the agreed shape gives null, and the caller says so on screen. No bar is drawn from numbers
 * that are not there.
 */
export function parseSnapshot(value: unknown): Snapshot | null {
  if (!isRecord(value)) return null;
  const { revision, completed, total, stages, stalled, failed, splash_painted_ms, revealed_ms } =
    value;
  if (!isCount(revision) || !isCount(completed) || !isCount(total)) return null;
  if (!Array.isArray(stages) || stages.length !== total) return null;
  const rows: StageReport[] = [];
  for (const stage of stages as unknown[]) {
    if (!isRecord(stage)) return null;
    const { id, done_ms } = stage;
    if (typeof id !== "string" || !isCountOrNull(done_ms)) return null;
    rows.push({ id, done_ms });
  }
  if (rows.filter((row) => row.done_ms !== null).length !== completed) return null;
  if (!isCountOrNull(splash_painted_ms) || !isCountOrNull(revealed_ms)) return null;
  let stall: Stall | null = null;
  if (stalled !== null) {
    stall = parseStall(stalled);
    if (stall === null) return null;
  }
  let failure: Failure | null = null;
  if (failed !== null) {
    failure = parseFailure(failed);
    if (failure === null) return null;
  }
  return {
    revision,
    completed,
    total,
    stages: rows,
    stalled: stall,
    failed: failure,
    splash_painted_ms,
    revealed_ms,
  };
}

/**
 * Keep whichever report is newer. The answer to a question and an event can cross on the way,
 * so the later arrival is not always the later state.
 */
export function newer(current: Snapshot | null, next: Snapshot): Snapshot {
  return current !== null && current.revision >= next.revision ? current : next;
}

/** One row of `timeline`: something that happened during startup, and when. */
export interface Moment {
  /** A stage id, or what the loading window or the main window did. */
  what: { stage: string } | "splash_painted" | "revealed";
  /** Milliseconds after launch, or null when it has not happened. */
  at_ms: number | null;
}

/**
 * Everything a report has a time for, in the order it happened. What has not happened comes
 * last, in the order the shell lists it.
 */
export function timeline(snapshot: Snapshot): Moment[] {
  const moments: Moment[] = [
    ...snapshot.stages.map((stage) => ({ what: { stage: stage.id }, at_ms: stage.done_ms })),
    { what: "splash_painted", at_ms: snapshot.splash_painted_ms },
    { what: "revealed", at_ms: snapshot.revealed_ms },
  ];
  const happened = moments.filter((moment) => moment.at_ms !== null);
  const open = moments.filter((moment) => moment.at_ms === null);
  // The sort is stable, so two things with the same time keep the shell's order.
  happened.sort((a, b) => (a.at_ms ?? 0) - (b.at_ms ?? 0));
  return [...happened, ...open];
}

/** Share of the startup stages that are done, from 0 to 1. */
export function fraction(snapshot: Snapshot | null): number {
  if (snapshot === null || snapshot.total === 0) return 0;
  return Math.min(1, Math.max(0, snapshot.completed / snapshot.total));
}
