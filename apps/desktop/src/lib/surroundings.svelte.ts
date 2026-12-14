// <wtl> project: orca | file: apps/desktop/src/lib/surroundings.svelte.ts | author: watchthelight </wtl>
// Drives the environment (environment.ts) from what the Pod reports: asks for the artwork of
// the recording that began, feeds the answer back, and lets the artwork go once nothing
// plays. The rules are the state machine's. This only does the waiting.
import { untrack } from "svelte";
import { prepare, type ArtSource } from "./art";
import { coverLight } from "./coverlight.svelte";
import { showsArtwork, step, sunrise, type Environment, type EnvironmentEvent } from "./environment";
import type { Item, PodView } from "./pod";
import { SETTLED_MS } from "./tone";

/** How long the artwork is kept on its way back to Sunrise: until the backdrop is still. */
const FADE_MS = SETTLED_MS + 100;

export class Surroundings {
  now = $state.raw<Environment>(sunrise);
  #fade: ReturnType<typeof setTimeout> | undefined;
  #source: ArtSource | undefined;
  /** Counts the requests for an artwork, so only the answer to the last one is used. */
  #asked = 0;

  /** Whether an artwork is what shows, so the foreground has to be the pale one. It is not
   * while the listener keeps the sky behind the window (lib/coverlight.svelte.ts): the artwork
   * is still kept ready then, and shows at once when the choice is turned back. */
  get luminous(): boolean {
    return coverLight.on && showsArtwork(this.now);
  }

  /** Whether a cover is there to light the window, whichever way the listener chose: the sun
   * dial offers to hide the sky only then. */
  get artwork(): boolean {
    return showsArtwork(this.now);
  }

  #feed(event: EnvironmentEvent): void {
    this.now = step(this.now, event);
    if (this.now.phase === "to_sunrise") {
      this.#fade ??= setTimeout(() => {
        this.#fade = undefined;
        this.#feed({ type: "faded" });
      }, FADE_MS);
    } else if (this.#fade !== undefined) {
      clearTimeout(this.#fade);
      this.#fade = undefined;
    }
  }

  /**
   * Keeps the environment in step with a Pod. It is called whenever the Pod reports or its
   * pictures come from somewhere else. Playback that has begun brings the artwork in. A pause
   * changes nothing, and once an artwork has been wanted the next track's follows it whether
   * that track plays yet or not. Without a current item the artwork goes.
   *
   * None of the methods here makes its caller depend on the environment: an effect that calls
   * one runs again for its own reasons only.
   */
  follow(view: PodView | null, art: ArtSource): void {
    untrack(() => {
      const item = view !== null && view.stage !== "over" ? view.queue.current : null;
      if (item === null) this.cleared();
      else if (view?.playback.timeline.state === "playing" || this.now.wanted !== null) {
        this.began(item, art);
      }
    });
  }

  /** The Pod's current item plays. Its artwork becomes the environment once it is decoded. */
  began(item: Item, art: ArtSource): void {
    untrack(() => {
      const key = item.id;
      if (this.#source !== art) {
        // Pictures come from somewhere else now. An artwork that could not be had before is
        // asked for again there.
        this.#source = art;
        if (this.now.wanted === key && !showsArtwork(this.now)) this.#feed({ type: "cleared" });
      }
      if (this.now.wanted === key) return;
      this.#feed({ type: "began", key });
      void this.#fetch(item, art);
    });
  }

  async #fetch(item: Item, art: ArtSource): Promise<void> {
    const key = item.id;
    this.#asked += 1;
    const asked = this.#asked;
    let url: string | null = null;
    try {
      url = await art.current(item);
    } catch {
      url = null;
    }
    // An answer to an earlier request, or for a recording that is no longer wanted, is
    // dropped here. The state machine would drop the second kind too.
    const stale = (): boolean => asked !== this.#asked || this.now.wanted !== key;
    if (stale()) return;
    const ready = url === null ? null : await prepare(url);
    if (stale()) return;
    if (url === null || ready === null) this.#feed({ type: "no_artwork", key });
    else {
      // The backdrop draws the small blurred copy where there is one (lib/art.ts).
      this.#feed({
        type: "artwork",
        key,
        url: ready.soft ?? url,
        brightness: ready.brightness,
        saturation: ready.saturation,
      });
    }
  }

  /** Nothing plays any more. */
  cleared(): void {
    untrack(() => this.#feed({ type: "cleared" }));
  }

  stop(): void {
    clearTimeout(this.#fade);
    this.#fade = undefined;
  }
}
