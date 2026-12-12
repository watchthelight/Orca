<!-- <wtl> project: orca | file: apps/desktop/src/ui/Avatar.svelte | author: watchthelight </wtl> -->
<!-- A person in a Pod: a disc in their color with the first letter of their name. An empty
     seat is the same disc as a dashed outline. -->
<script lang="ts">
  import { initial } from "../lib/pod";
  import Icon from "./Icon.svelte";

  let {
    name = null,
    hue = 0,
    size = 32,
    away = false,
  }: {
    /** Null for a seat nobody sits in. */
    name?: string | null;
    hue?: number;
    size?: number;
    /** The person's connection is down. */
    away?: boolean;
  } = $props();
</script>

{#if name === null}
  <span class="avatar avatar--empty" style:--size="{size}px" aria-hidden="true">
    <Icon name="plus" size={Math.max(14, Math.round(size * 0.3))} />
  </span>
{:else}
  <span class="avatar" class:avatar--away={away} style:--size="{size}px" style:--hue={hue} aria-hidden="true">
    {initial(name)}
  </span>
{/if}

<style>
  .avatar {
    flex: none;
    display: grid;
    place-items: center;
    width: var(--size);
    height: var(--size);
    border-radius: 50%;
    background: oklch(0.73 0.045 var(--hue));
    color: oklch(0.3 0.03 var(--hue));
    font: 600 calc(var(--size) * 0.4) / 1 var(--font-ui);
    transition: opacity var(--t-move) var(--ease);
  }

  .avatar--away {
    opacity: 0.45;
  }

  .avatar--empty {
    border: 1.5px dashed var(--rule);
    background: none;
    color: var(--fg-soft);
  }

  @media (forced-colors: active) {
    .avatar {
      border: 1px solid CanvasText;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .avatar {
      transition: none;
    }
  }
</style>
