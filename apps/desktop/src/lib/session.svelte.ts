// <wtl> project: orca | file: apps/desktop/src/lib/session.svelte.ts | author: watchthelight </wtl>
// The Pod this window is in, as the page holds it: the last view and the last numbers the shell
// sent, and the requests the page makes. Nothing about a Pod is decided here. The engine in
// the shell decides, and this keeps what it reported.
import { onCloseAsked, onPodRefused, onPodView, onQuitAsked, onTelemetry } from "./events";
import {
  hasKind,
  type Command,
  type FindFailure,
  type Hit,
  type Linked,
  type PodView,
  type Presets,
  type Reach,
  type Refusal,
  type StartFailure,
  type Telemetry,
} from "./pod";
import * as shell from "./shell";

/** What the Pod screens ask of whatever is behind them: the shell, or the laboratory. */
export interface PodLink {
  /** Asks the Pod for something. Resolves to why not, or to null when it was carried out. */
  send(command: Command): Promise<Refusal | null>;
  /** Tracks for a search text. Rejects with a `FindFailure`. */
  search(query: string): Promise<Hit[]>;
  /** What a pasted track link names. Rejects with a `FindFailure`. */
  link(text: string): Promise<Linked>;
  /**
   * Hears what the Pod refused when it was not asked through `send`: play, pause and resync
   * on the tray icon. Returns how to stop hearing. Missing where there is no tray icon.
   */
  refusals?(report: (refusal: Refusal) => void): () => void;
}

/** A failure the shell sent, or one made from whatever else went wrong. */
export function findFailure(error: unknown): FindFailure {
  return hasKind<FindFailure>(error) ? error : { kind: "failed", detail: shell.reason(error) };
}

export class Session implements PodLink {
  /** The Pod as the shell last reported it, or null outside one. */
  view = $state.raw<PodView | null>(null);
  /** The page's clock (`performance.now()`) when `view` arrived. */
  viewAt = $state(0);
  telemetry = $state.raw<Telemetry | null>(null);
  reach = $state.raw<Reach | null>(null);
  presets = $state.raw<Presets | null>(null);
  /** Somebody chose Quit on the tray icon while the Pod runs, and has not answered yet. */
  quitAsked = $state(false);
  /** The window was asked to close during the Pod and the shell left it open for the page. */
  closeAsked = $state(false);

  #stops: (() => void)[] = [];
  /** False between leaving one Pod and starting the next, when a late report must not land. */
  #open = false;
  /** Counts starts and closes, so a start that was overtaken by a close knows it. */
  #turn = 0;
  #refusals = new Set<(refusal: Refusal) => void>();

  /** Starts listening to the shell, and picks up a Pod that is already running. */
  async attach(): Promise<void> {
    const stops = await Promise.all([
      onPodView((view) => this.#take(view)),
      onTelemetry((telemetry) => {
        if (this.#open) this.telemetry = telemetry;
      }),
      onQuitAsked(() => {
        this.quitAsked = true;
      }),
      onCloseAsked(() => {
        this.closeAsked = true;
      }),
      onPodRefused((refusal) => {
        if (!this.#open) return;
        for (const report of this.#refusals) report(refusal);
      }),
    ]);
    this.#stops.push(...stops);
    try {
      const running = await shell.podView();
      if (running !== null && this.view === null) {
        this.#open = true;
        this.#take(running);
        await this.#facts();
      }
    } catch (error) {
      console.error("could not ask the shell for the Pod", error);
    }
  }

  detach(): void {
    for (const stop of this.#stops.splice(0)) stop();
  }

  #take(view: PodView): void {
    if (!this.#open) return;
    this.view = view;
    this.viewAt = performance.now();
  }

  async #facts(): Promise<void> {
    const [reach, telemetry, presets] = await Promise.all([
      shell.podReach(),
      shell.podTelemetry(),
      this.presets ?? shell.syncPresets(),
    ]);
    this.reach = reach;
    this.telemetry ??= telemetry;
    this.presets = presets;
  }

  /** Creates a Pod, or joins the one `invitation` names. Resolves to why not, or to null. */
  async start(who: shell.Identity, invitation: string | null): Promise<StartFailure | null> {
    const turn = ++this.#turn;
    this.view = null;
    this.telemetry = null;
    this.reach = null;
    this.#open = true;
    try {
      if (invitation === null) await shell.podCreate(who);
      else await shell.podJoin(who, invitation);
    } catch (error) {
      if (turn === this.#turn) {
        this.#open = false;
        this.view = null;
      }
      if (hasKind<StartFailure>(error)) return error;
      return { kind: "network", detail: shell.reason(error) };
    }
    if (turn !== this.#turn) {
      // Left while the shell was making the Pod: it was made after the page let go of it.
      if (!this.#open) await this.#closeShell();
      return null;
    }
    // The Pod runs from here. A reading that fails now is logged and does not undo it; the
    // next view from the shell brings the page up to date.
    try {
      const view = await shell.podView();
      if (turn === this.#turn && view !== null && this.view === null) this.#take(view);
      if (turn === this.#turn) await this.#facts();
    } catch (error) {
      console.error("could not read the new Pod", error);
    }
    return null;
  }

  async #closeShell(): Promise<void> {
    try {
      await shell.podClose();
    } catch (error) {
      console.error("could not close the Pod", error);
    }
  }

  async send(command: Command): Promise<Refusal | null> {
    try {
      await shell.podCommand(command);
      return null;
    } catch (error) {
      if (hasKind<Refusal>(error)) return error;
      return { kind: "invalid", what: shell.reason(error) };
    }
  }

  refusals(report: (refusal: Refusal) => void): () => void {
    this.#refusals.add(report);
    return () => {
      this.#refusals.delete(report);
    };
  }

  search(query: string): Promise<Hit[]> {
    return shell.trackSearch(query);
  }

  link(text: string): Promise<Linked> {
    return shell.trackLink(text);
  }

  /** Leaves or ends the Pod and forgets it. */
  async close(): Promise<void> {
    this.#turn += 1;
    this.#open = false;
    this.view = null;
    this.telemetry = null;
    this.reach = null;
    this.quitAsked = false;
    this.closeAsked = false;
    await this.#closeShell();
  }
}
