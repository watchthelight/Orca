<!-- <wtl> project: orca | file: apps/desktop/src/chrome/Frame.svelte | author: watchthelight </wtl> -->
<!-- The window as one surface: the environment behind, the screen, and the title bar over it.
     The environment is the page's own background in Sunrise, so nothing on a screen boxes
     itself off from it. The compact player is all screen and brings its own window controls.
     While the window goes from one size to the other only the environment shows. -->
<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import TitleBar from "./TitleBar.svelte";

  let {
    tone = "sunrise",
    bare = false,
    veiled = false,
    actions,
    backdrop,
    children,
  }: {
    /** Which set of foreground colors is in force. */
    tone?: "sunrise" | "luminous";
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

<div class="app" data-env={tone} data-active={active} data-bare={bare} data-veiled={veiled}>
  {@render backdrop?.()}
  <main class="app__screen">
    {@render children()}
  </main>
  {#if !bare && !veiled}
    <TitleBar {actions} />
  {/if}
</div>

<style>
  /* The screen comes first in the document, so the keyboard reaches it before the window
     controls. The grid puts the title bar on top. The foreground colors are registered
     properties (tokens.css), so this one transition carries every text and line on the screen
     from one environment's tone to the other's. */
  .app {
    position: relative;
    height: 100%;
    display: grid;
    grid-template-rows: var(--bar-height) minmax(0, 1fr);
    color: var(--fg);
    transition:
      --fg var(--t-tone) var(--ease),
      --fg-soft var(--t-tone) var(--ease),
      --rule var(--t-tone) var(--ease),
      --rule-soft var(--t-tone) var(--ease),
      --solid var(--t-tone) var(--ease),
      --on-solid var(--t-tone) var(--ease),
      --wash var(--t-tone) var(--ease),
      --wash-strong var(--t-tone) var(--ease);
  }

  .app__screen {
    position: relative;
    grid-row: 2;
    min-height: 0;
    transition: opacity var(--t-move) var(--ease);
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
    .app,
    .app__screen {
      transition: none;
    }
  }
</style>
