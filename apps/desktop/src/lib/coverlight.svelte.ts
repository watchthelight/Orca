// <wtl> project: orca | file: apps/desktop/src/lib/coverlight.svelte.ts | author: watchthelight </wtl>
// Whether the cover of the track that plays is the light behind the window (Luminous), or the
// sky stays there while it plays. The listener chooses, in Settings or on the dial in the
// title bar (chrome/Sundial.svelte). Whoever reads `on` in an effect or a template follows it.

import { coverLightKept, storeCoverLight } from "./profile";

class CoverLight {
  #on = $state(coverLightKept());

  /** The cover lights the window while a track plays. */
  get on(): boolean {
    return this.#on;
  }

  set(on: boolean): void {
    this.#on = on;
    storeCoverLight(on);
  }
}

export const coverLight = new CoverLight();
