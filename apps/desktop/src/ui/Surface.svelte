<!-- <wtl> project: orca | file: apps/desktop/src/ui/Surface.svelte | author: watchthelight </wtl> -->
<!-- The one place a screen stands in. When `key` changes, the screen that is replaced and the
     one that replaces it share the place for a moment: one fades out, the other in, over each
     other (lib/enter.ts). The window around them, its bar and its light, does not change.
     The screen that leaves takes no input: Svelte marks it inert while it goes.
     Its classes are `screens`, not `surface`: that name is the raised panel of styles/ui.css,
     with a border, a ground and a blur of what lies behind it, and a component's class of the
     same name gets all of that too (src/styles/classes.test.js). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { screen } from "../lib/enter";

  let { key, children }: { key: string; children: Snippet } = $props();
</script>

<div class="screens">
  {#key key}
    <div class="screens__one" transition:screen>
      {@render children()}
    </div>
  {/key}
</div>

<style>
  .screens {
    display: grid;
    height: 100%;
    min-height: 0;
  }

  /* Both screens lie in the one cell, so neither moves the other while they cross. */
  .screens__one {
    grid-area: 1 / 1;
    position: relative;
    min-width: 0;
    min-height: 0;
    height: 100%;
  }
</style>
