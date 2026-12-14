<!-- <wtl> project: orca | file: apps/desktop/src/chrome/TitleBar.svelte | author: watchthelight </wtl> -->
<!-- The window's own title bar. It has no background, so the environment shows through it. The
     bar is the handle the window is moved by, a double click on it maximizes, and the three
     controls on the right sit where Windows puts them and answer the way Windows' own do.
     Left of them is the sun dial (Sundial.svelte), where a switch between light and dark
     would sit. -->
<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { brand } from "../strings/brand";
  import { chrome as words } from "../strings/chrome";
  import Sundial from "./Sundial.svelte";
  import * as frame from "./window";

  let {
    actions,
    covered = false,
  }: {
    /** Controls a screen adds to the bar, left of the window controls. */
    actions?: Snippet | undefined;
    /** A cover is the light behind the window, so the sun dial has no sky to turn. */
    covered?: boolean;
  } = $props();

  let maximized = $state(false);

  // The glyphs Windows 11 draws in its own title bars, from the icon font it ships.
  const glyph = {
    minimize: "\ue921",
    maximize: "\ue922",
    restore: "\ue923",
    close: "\ue8bb",
  } as const;

  onMount(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void frame
      .watchMaximized((value) => {
        maximized = value;
      })
      .then((unwatch) => {
        if (gone) unwatch();
        else stop = unwatch;
      });
    return () => {
      gone = true;
      stop?.();
    };
  });
</script>

<header class="bar" data-tauri-drag-region="deep">
  <div class="bar__identity">
    <span class="mark" aria-hidden="true"></span>
    <span class="bar__name">{brand.name}</span>
  </div>
  <div class="bar__actions">
    {@render actions?.()}
    <Sundial {covered} />
  </div>
  <div class="bar__controls">
    <button class="cap" type="button" aria-label={words.minimize} onclick={frame.minimize}>
      <span aria-hidden="true">{glyph.minimize}</span>
    </button>
    <button
      class="cap"
      type="button"
      aria-label={maximized ? words.restore : words.maximize}
      onclick={frame.toggleMaximize}
    >
      <span aria-hidden="true">{maximized ? glyph.restore : glyph.maximize}</span>
    </button>
    <button class="cap cap--close" type="button" aria-label={words.close} onclick={frame.close}>
      <span aria-hidden="true">{glyph.close}</span>
    </button>
  </div>
</header>

<style>
  .bar {
    position: relative;
    grid-row: 1;
    display: flex;
    align-items: stretch;
    height: var(--bar-height);
    min-width: 0;
  }

  .bar__identity {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-left: var(--s4);
  }

  .bar__name {
    font: var(--text-label);
  }

  .bar__actions {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--s1);
    padding-right: var(--s2);
    min-width: 0;
  }

  .bar__controls {
    display: flex;
  }

  /* 46 pixels wide and the bar's full height, flush with the corner, as on any Windows window. */
  .cap {
    width: 46px;
    border: 0;
    background: none;
    font: 10px/1 var(--font-caption);
    transition: background-color var(--t-press) var(--ease);
  }

  .cap:hover {
    background: var(--wash-strong);
  }

  .cap:active {
    background: var(--wash);
  }

  .cap--close:hover {
    background: var(--close);
    color: #fff;
  }

  .cap--close:active {
    background: var(--close-press);
    color: #fff;
  }

  .cap:focus-visible {
    outline-offset: -2px;
  }

  /* While another window has the focus the bar steps back, as Windows' own title bars do. */
  :global(.app[data-active="false"]) .bar__identity,
  :global(.app[data-active="false"]) .cap:not(:hover) {
    opacity: 0.55;
  }

  @media (prefers-reduced-motion: reduce) {
    .cap {
      transition: none;
    }
  }
</style>
