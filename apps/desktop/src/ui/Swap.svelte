<!-- <wtl> project: orca | file: apps/desktop/src/ui/Swap.svelte | author: watchthelight </wtl> -->
<!-- A label that can change where it stands: "Create a Pod" to "Connecting" on the same
     button. The two labels cross in one place, softened by a small blur (lib/enter.ts), and
     the control around them keeps its size. -->
<script lang="ts">
  import { label } from "../lib/enter";

  let { text }: { text: string } = $props();
</script>

<span class="swap">
  {#key text}
    <span class="swap__label" transition:label>{text}</span>
  {/key}
</span>

<style>
  .swap {
    display: inline-grid;
    justify-items: center;
  }

  .swap__label {
    grid-area: 1 / 1;
    white-space: nowrap;
  }
</style>
