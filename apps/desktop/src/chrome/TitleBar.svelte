<!-- <wtl> project: orca | file: apps/desktop/src/chrome/TitleBar.svelte | author: watchthelight </wtl> -->
<!-- The window's own title bar. It has no background, so the environment shows through it. The
     bar is the handle the window is moved by, a double click on it maximizes, and the three
     controls on the right sit where Windows puts them and answer the way Windows' own do,
     drawn as Orca's own small squares.
     Left of them is the sun dial (Sundial.svelte), where a switch between light and dark
     would sit. -->
<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { brand } from "../strings/brand";
  import { chrome as words } from "../strings/chrome";
  import Icon from "../ui/Icon.svelte";
  import Sundial from "./Sundial.svelte";
  import * as frame from "./window";

  let {
    actions,
    covered = false,
    artwork = false,
  }: {
    /** Controls a screen adds to the bar, left of the window controls. */
    actions?: Snippet | undefined;
    /** A cover is the light behind the window, so the sun dial has no sky to turn. */
    covered?: boolean;
    /** A cover is there that could light the window. */
    artwork?: boolean;
  } = $props();

  let maximized = $state(false);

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
    <Sundial {covered} {artwork} />
  </div>
  <div class="bar__controls">
    <button class="cap corner" type="button" aria-label={words.minimize} onclick={frame.minimize}>
      <Icon name="minimize" />
    </button>
    <button
      class="cap corner"
      type="button"
      aria-label={maximized ? words.restore : words.maximize}
      onclick={frame.toggleMaximize}
    >
      <Icon name={maximized ? "restore" : "maximize"} />
    </button>
    <button class="cap cap--close corner" type="button" aria-label={words.close} onclick={frame.close}>
      <Icon name="x" />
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
    align-items: center;
    gap: var(--s1);
    padding-right: var(--s1);
  }

  /* The window's three controls are Orca's own: the small square of the sun dial beside them,
     with the same marks and the same ground under a pointer. They stand where Windows puts
     them and answer the way its own do. */
  .cap {
    --r: var(--r-row);
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg-soft);
    transition: background-color var(--t-press) var(--ease);
  }

  .cap:hover {
    color: var(--fg);
  }

  .cap:hover {
    background: var(--wash);
  }

  .cap:active {
    background: var(--wash-strong);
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
