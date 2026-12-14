<!-- <wtl> project: orca | file: apps/desktop/src/ui/Surface.svelte | author: watchthelight </wtl> -->
<!-- The one place a screen stands in. When `key` changes, the screen that is replaced and the
     one that replaces it share the place for a moment: one fades out, the other in, over each
     other (lib/enter.ts). The window around them, its bar and its light, does not change.
     The screen that leaves takes no input: Svelte marks it inert while it goes. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { screen } from "../lib/enter";

  let { key, children }: { key: string; children: Snippet } = $props();
</script>

<div class="surface">
  {#key key}
    <div class="surface__screen" transition:screen>
      {@render children()}
    </div>
  {/key}
</div>

<style>
  .surface {
    display: grid;
    height: 100%;
    min-height: 0;
  }

  /* Both screens lie in the one cell, so neither moves the other while they cross. */
  .surface__screen {
    grid-area: 1 / 1;
    position: relative;
    min-width: 0;
    min-height: 0;
    height: 100%;
  }
</style>
