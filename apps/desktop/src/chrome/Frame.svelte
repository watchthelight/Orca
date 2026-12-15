<!-- <wtl> project: orca | file: apps/desktop/src/chrome/Frame.svelte | author: watchthelight </wtl> -->
<!-- The window as one surface: the environment behind, the screen, and the title bar over it.
     The environment is the page's own background in Sunrise, so nothing on a screen boxes
     itself off from it. At night the stars lie on it, under everything else. The compact player is all screen and brings its own window controls.
     While the window goes from one size to the other only the environment shows. A change of
     tone goes in the order lib/tone.ts gives: the text never goes away, and while the ground
     behind it crosses from light to dark a backing of the new tone keeps it legible. -->
<script lang="ts">
  import { onMount, untrack, type Snippet } from "svelte";
  import { BACKING, CROSS_MS, IN_MS, toneSteps, type Tone, type TonePhase } from "../lib/tone";
  import Stars from "./Stars.svelte";
  import TitleBar from "./TitleBar.svelte";

  let {
    tone = "sunrise",
    artwork = false,
    bare = false,
    veiled = false,
    actions,
    backdrop,
    children,
  }: {
    /** Which set of foreground colors is in force. */
    tone?: Tone;
    /** A cover is there that could light the window (lib/surroundings.svelte.ts). */
    artwork?: boolean;
    /** No title bar: the screen has the whole window. */
    bare?: boolean;
    /** Neither the screen nor the title bar is drawn. */
    veiled?: boolean;
    /** Controls a screen adds to the title bar. */
    actions?: Snippet | undefined;
    /** What lies between the Sunrise light and the screen: the artwork environment. */
    backdrop?: Snippet | undefined;
    children: Snippet;
  } = $props();

  let active = $state(true);
  /** The tone the screen and the backdrop show now, which follows `tone` in steps. */
  let drawn = $state<Tone>(untrack(() => tone));
  let phase = $state<TonePhase>("shown");

  $effect(() => {
    const wanted = tone;
    if (wanted === untrack(() => drawn)) {
      return;
    }
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const timers = toneSteps(reduced).map((step) =>
      setTimeout(() => {
        phase = step.phase;
        if (step.switches) drawn = wanted;
      }, step.at),
    );
    return () => timers.forEach(clearTimeout);
  });

  onMount(() => {
    const focused = (): void => {
      active = true;
    };
    const blurred = (): void => {
      active = false;
    };
    window.addEventListener("focus", focused);
    window.addEventListener("blur", blurred);
    return () => {
      window.removeEventListener("focus", focused);
      window.removeEventListener("blur", blurred);
    };
  });
</script>

<div
  class="app"
  data-env={drawn}
  data-phase={phase}
  data-active={active}
  data-bare={bare}
  data-veiled={veiled}
  style:--t-cross="{CROSS_MS}ms"
  style:--t-in="{IN_MS}ms"
  style:--backing={BACKING}
>
  <Stars covered={drawn === "luminous"} />
  {@render backdrop?.()}
  <div class="app__backing" aria-hidden="true"></div>
  <main class="app__screen">
    {@render children()}
  </main>
  {#if !bare && !veiled}
    <TitleBar {actions} covered={drawn === "luminous"} {artwork} />
  {/if}
</div>

<style>
  /* The screen comes first in the document, so the keyboard reaches it before the window
     controls. The grid puts the title bar on top. The foreground colors switch at once,
     together with the backing under them (lib/tone.ts). */
  .app {
    /* The sky's colours for the stars, the backing and the ground under a cover, passed on
       from the body by name: they are not inherited (styles/tokens.css). */
    --sky-backing: inherit;
    --art-ground: inherit;
    --stars: inherit;
    position: relative;
    height: 100%;
    display: grid;
    grid-template-rows: var(--bar-height) minmax(0, 1fr);
    color: var(--fg);
  }

  .app__screen {
    position: relative;
    grid-row: 2;
    min-height: 0;
    transition: opacity var(--t-in) var(--ease);
  }

  .app > :global(.bar) {
    transition: opacity var(--t-in) var(--ease);
  }

  /* The new tone's own ground under the foreground while the backdrop crosses: there at once
     with the new text color, gone over a moment once the backdrop is still. */
  .app__backing {
    --sky-backing: inherit;
    --art-ground: inherit;
    position: absolute;
    inset: 0;
    pointer-events: none;
    background: var(--sky-backing);
    opacity: 0;
    transition: opacity var(--t-in) var(--ease);
  }

  .app[data-env="luminous"] .app__backing {
    background: var(--art-ground);
  }

  .app[data-phase="backed"] .app__backing {
    opacity: var(--backing);
    transition: none;
  }

  .app[data-bare="true"] {
    grid-template-rows: minmax(0, 1fr);
  }

  .app[data-bare="true"] .app__screen {
    grid-row: 1;
  }

  /* Gone at once, and back over a moment. */
  .app[data-veiled="true"] .app__screen {
    visibility: hidden;
    opacity: 0;
    transition: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .app__screen,
    .app__backing,
    .app > :global(.bar) {
      transition: none;
    }
  }

  /* The title bar comes back with the full window after the compact player, and fades in with
     the screen instead of appearing ahead of it. */
  @starting-style {
    .app > :global(.bar) {
      opacity: 0;
    }
  }
</style>
