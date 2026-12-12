// <wtl> project: orca | file: apps/desktop/src/strings/startup.ts | author: watchthelight </wtl>
// Everything the loading window can say. The shell reports stages and failures by id, and the
// wording for each id is here.

/** How a startup stage is worded. `waitingFor` finishes "ORCA is waiting for ...". */
export interface StageWords {
  done: string;
  waitingFor: string;
}

const stages: Record<string, StageWords> = {
  shell: { done: "Shell started", waitingFor: "the application shell to start" },
  request: { done: "Interface requested", waitingFor: "the main window to begin loading" },
  page: { done: "Interface loaded", waitingFor: "the interface to load" },
  interface: { done: "Interface ready", waitingFor: "the interface to draw itself" },
};

/** Finishes "ORCA could not start: ...". */
const failures: Record<string, string> = {
  open_main: "the main window could not be opened",
  show_main: "the main window could not be shown",
};

/** The ids this file has wording for. The tests hold them against what the shell sends. */
export const knownStages: readonly string[] = Object.keys(stages);
export const knownFailures: readonly string[] = Object.keys(failures);

/** Wording for a stage. An id this build has no wording for is shown as it is. */
export function stageWords(id: string): StageWords {
  return stages[id] ?? { done: id, waitingFor: `the startup step "${id}"` };
}

export function failureWords(step: string): string {
  return failures[step] ?? `the startup step "${step}" failed`;
}

export const startup = {
  loading: "Loading",
  stalled: "Still loading",
  stopped: "Loading stopped",
  close: "Close ORCA",
  /** What a screen reader says for the bar before the first report. */
  starting: "Starting",
  stepsDone: (done: number, total: number): string => `${done} of ${total} startup steps done`,
  seconds: (count: number): string => (count === 1 ? "1 second" : `${count} seconds`),
  stalledFor: (time: string, waitingFor: string): string =>
    `ORCA has been starting for ${time} and is waiting for ${waitingFor}.`,
  failed: (what: string, detail: string): string => `ORCA could not start: ${what} (${detail}).`,
  /** The loading window itself is in trouble. `reason` is one of the two below. */
  lostTrack: (reason: string): string => `This window lost track of startup: ${reason}.`,
  badReport: "the application sent a progress report it does not understand",
  unreachable: (reason: string): string => `it could not reach the application (${reason})`,
  cannotClose: (reason: string): string =>
    `ORCA could not be closed from here (${reason}). Press Alt+F4 to close this window.`,
} as const;
