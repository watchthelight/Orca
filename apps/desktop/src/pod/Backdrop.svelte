<!-- <wtl> project: orca | file: apps/desktop/src/pod/Backdrop.svelte | author: watchthelight </wtl> -->
<!-- The artwork environment: the cover of the recording that plays, blurred and darkened,
     behind the whole window. The picture is a small copy blurred in proportion to its own size
     (lib/art.ts) and drawn larger with the window, so its softness does not depend on the
     window's size; the blur here only smooths the enlargement. Two pictures take turns. The
     next cover is put into the one that is not showing and fades in over the other, so a
     change of track never passes through an empty or a white frame. In Sunrise this layer is transparent and the page's own light
     shows. -->
<script lang="ts">
  import type { Environment } from "../lib/environment";

  let { environment }: { environment: Environment } = $props();

  const first = $derived(environment.buffers[0]);
  const second = $derived(environment.buffers[1]);
</script>

<div class="backdrop" aria-hidden="true">
  {#if first !== null}
    {#key first.key}
      <img
        class="backdrop__art"
        class:backdrop__art--front={environment.front === 0}
        src={first.url}
        alt=""
        decoding="sync"
        style:--brightness={first.brightness}
        style:--saturation={first.saturation ?? 1.15}
      />
    {/key}
  {/if}
  {#if second !== null}
    {#key second.key}
      <img
        class="backdrop__art"
        class:backdrop__art--front={environment.front === 1}
        src={second.url}
        alt=""
        decoding="sync"
        style:--brightness={second.brightness}
        style:--saturation={second.saturation ?? 1.15}
      />
    {/key}
  {/if}
  <div class="backdrop__shade"></div>
</div>

<style>
  /* The layer keeps the order of its pictures to itself, so that at full opacity too the
     screen and the title bar stay above it. */
  .backdrop {
    /* Not inherited (styles/tokens.css): taken from the frame by name. */
    --art-ground: inherit;
    position: absolute;
    inset: 0;
    isolation: isolate;
    overflow: hidden;
    background: var(--art-ground);
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--t-cross) var(--ease);
  }

  /* The frame says when: only once the foreground has gone (chrome/Frame.svelte). */
  :global(.app[data-env="luminous"]) > .backdrop {
    opacity: 1;
  }

  /* The picture is larger than the window, so the soft edge the blur makes lies outside it.
     The picture behind stays whole until the one in front has covered it, then drops out. */
  .backdrop__art {
    position: absolute;
    inset: -12%;
    width: 124%;
    height: 124%;
    object-fit: cover;
    filter: blur(var(--art-blur)) brightness(var(--brightness)) saturate(var(--saturation));
    opacity: 0;
  }

  /* The picture behind is whole for as long as the one in front takes to cover it, then drops
     out. Whole, also when it was still fading in itself: a third cover that comes quickly then
     fades in over a full picture, never over the dark ground. */
  .backdrop__art:not(.backdrop__art--front) {
    animation: behind var(--t-art) step-end;
  }

  @keyframes behind {
    from {
      opacity: 1;
    }
    to {
      opacity: 0;
    }
  }

  .backdrop__art--front {
    z-index: 1;
    opacity: 1;
    transition: opacity var(--t-art) var(--ease-ambient);
  }

  @starting-style {
    .backdrop__art--front {
      opacity: 0;
    }
  }

  /* A little more depth toward the lower edge, where the small text is. */
  .backdrop__shade {
    position: absolute;
    inset: 0;
    z-index: 2;
    background: linear-gradient(to bottom, rgb(0 0 0 / 0.06), rgb(0 0 0 / 0.22));
  }

  @media (forced-colors: active) {
    .backdrop {
      display: none;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    /* The picture behind is named as its own rule names it: a plainer selector lost to that
       rule, and the old picture kept its timed drop behind the new one. */
    .backdrop,
    .backdrop__art,
    .backdrop__art:not(.backdrop__art--front),
    .backdrop__art--front {
      transition: none;
      animation: none;
    }
  }
</style>
