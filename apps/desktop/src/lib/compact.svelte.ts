// <wtl> project: orca | file: apps/desktop/src/lib/compact.svelte.ts | author: watchthelight </wtl>
// The compact player as the page keeps it: whether the small layout shows, and the asking of
// the shell to size the window for it. The page cannot size, place or layer a window itself,
// and the shell does no more than that (src-tauri/src/compact.rs).
//
// Between the two sizes nothing but the environment shows. A full layout in a small window, or
// the small layout in a full one, would otherwise be on screen for as long as the window takes.
import { tick } from "svelte";
import { reducedMotion } from "./motion";
import { compactOnTop, storeCompactOnTop } from "./profile";
import * as shell from "./shell";

/** A page narrower than this is in the compact player's window, a wider one in a full window. */
const NARROW = 620;
/** How long the page waits for its window to arrive at the other size before it draws anyway. */
const PATIENCE_MS = 800;

function inShell(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

/** Resolves when the page is as wide as the window it was promised, or when patience is over. */
function arrived(narrow: boolean): Promise<void> {
  return new Promise((resolve) => {
    const there = (): boolean => window.innerWidth < NARROW === narrow;
    if (there()) {
      resolve();
      return;
    }
    const done = (): void => {
      window.removeEventListener("resize", look);
      clearTimeout(patience);
      resolve();
    };
    const look = (): void => {
      if (there()) done();
    };
    const patience = setTimeout(done, PATIENCE_MS);
    window.addEventListener("resize", look);
  });
}

export class CompactPlayer {
  /** The small layout shows. */
  on = $state(false);
  /** The window is on its way from one size to the other. */
  switching = $state(false);
  /** The compact player is kept above other windows. Remembered between runs. */
  onTop = $state(compactOnTop());

  /** One change at a time: a second one waits for the first to be done. */
  #last: Promise<unknown> = Promise.resolve();
  /** The window is left as it is and only the layout changes. */
  #layoutOnly: boolean;

  /**
   * `layoutOnly` is for the design laboratory, which is started in a window of the size it
   * wants to look at.
   */
  constructor(start: { on?: boolean; layoutOnly?: boolean } = {}) {
    this.on = start.on ?? false;
    this.#layoutOnly = (start.layoutOnly ?? false) || !inShell();
  }

  /**
   * Shows the compact player, or the full window again. Resolves to why that could not be
   * done, or to null. Outside the shell there is no window to size, and only the layout
   * changes.
   */
  show(on: boolean): Promise<string | null> {
    const next = this.#last.then(() => this.#show(on));
    this.#last = next;
    return next;
  }

  async #show(on: boolean): Promise<string | null> {
    if (on === this.on) return null;
    if (this.#layoutOnly) {
      this.on = on;
      return null;
    }
    this.switching = true;
    await tick();
    let why: string | null = null;
    try {
      // The window moves from one size to the other, unless Windows' animation effects are off.
      await shell.compactPlayer(on, on && this.onTop, !reducedMotion());
      await arrived(on);
    } catch (error) {
      why = shell.reason(error);
    }
    // A window that could not be made small keeps the full layout. One that could not be made
    // full again gets the full layout all the same: nothing in the small one would help.
    this.on = on && why === null;
    this.switching = false;
    return why;
  }

  /** Keeps the compact player above other windows, or stops. Resolves like `show`. */
  keepOnTop(onTop: boolean): Promise<string | null> {
    const next = this.#last.then(async () => {
      if (!this.#layoutOnly && this.on) {
        try {
          await shell.compactPlayer(true, onTop);
        } catch (error) {
          return shell.reason(error);
        }
      }
      this.onTop = onTop;
      storeCompactOnTop(onTop);
      return null;
    });
    this.#last = next;
    return next;
  }

  /**
   * Makes sure a page that has just loaded is in a full window. A page that is loaded again
   * while the window is small would otherwise draw the full layout into it.
   */
  async settle(): Promise<void> {
    if (this.#layoutOnly || this.on) return;
    try {
      await shell.compactPlayer(false, false);
    } catch (error) {
      console.error("could not ask the shell for the full window", error);
    }
  }
}
