<!-- <wtl> project: orca | file: apps/desktop/src/ui/Confirm.svelte | author: watchthelight </wtl> -->
<!-- The moment a success is felt: a check and a few words arrive, stay still for a moment, and
     go. A new success, even with the same words, starts the moment again. Nothing waits on it:
     the control that caused it takes the next press at once. docs/design/motion.md, "Success".
     With less motion asked for, the words stand still for the same moment and then go. -->
<script lang="ts">
  import { DURATION, EASE, motionMs } from "../lib/motion";
  import { SCALE_FROM } from "../lib/pages";
  import Icon from "./Icon.svelte";

  let {
    said,
    stamp,
  }: {
    /** What succeeded, in a few words, or null when nothing has. */
    said: string | null;
    /** Changes with every success, so the same words can be felt twice. */
    stamp: number;
  } = $props();

  let chip = $state<HTMLElement | null>(null);
  let shown = $state<string | null>(null);

  $effect(() => {
    const words = said;
    void stamp;
    if (words === null) return;
    shown = words;
    const node = chip;
    if (node === null) return;
    const enter = motionMs(DURATION.enter);
    const exit = motionMs(DURATION.exit);
    const total = enter + DURATION.hold + exit;
    const motion = node.animate(
      [
        { opacity: 0, transform: `scale(${SCALE_FROM})`, offset: 0, easing: EASE.enter },
        { opacity: 1, transform: "none", offset: enter / total },
        { opacity: 1, transform: "none", offset: (enter + DURATION.hold) / total, easing: EASE.exit },
        { opacity: 0, transform: "none", offset: 1 },
      ],
      { duration: total, fill: "both" },
    );
    motion.onfinish = () => {
      if (shown === words) shown = null;
    };
    return () => motion.cancel();
  });
</script>

<!-- Always in the page, so the words are announced when they come. -->
<span class="confirm corner" class:confirm--off={shown === null} role="status" bind:this={chip}>
  {#if shown !== null}
    <Icon name="check" size={14} />
    <span>{shown}</span>
  {/if}
</span>

<style>
  .confirm {
    --r: var(--r-control);
    display: inline-flex;
    align-items: center;
    gap: var(--s1);
    padding: var(--s1) var(--s2);
    background: var(--wash-strong);
    color: var(--fg);
    font: var(--text-meta);
    font-weight: 600;
    white-space: nowrap;
    pointer-events: none;
  }

  .confirm--off {
    opacity: 0;
  }
</style>
