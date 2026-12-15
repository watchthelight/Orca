<!-- <wtl> project: orca | file: apps/desktop/src/ui/Avatar.svelte | author: watchthelight </wtl> -->
<!-- A person in a Pod: their picture in a disc when they chose one, else a disc in their color
     with the first letter of their name. An empty seat is the same disc as a dashed outline. -->
<script lang="ts">
  import { body } from "../lib/enter";
  import { initial } from "../lib/pod";
  import Icon from "./Icon.svelte";

  let {
    name = null,
    hue = 0,
    size = 32,
    away = false,
    picture = null,
  }: {
    /** Null for a seat nobody sits in. */
    name?: string | null;
    hue?: number;
    size?: number;
    /** The person's connection is down. */
    away?: boolean;
    /** The person's picture as an image address (a data address), or null. */
    picture?: string | null;
  } = $props();
</script>

{#if name === null}
  <span class="avatar avatar--empty" style:--size="{size}px" aria-hidden="true">
    <Icon name="plus" size={Math.max(14, Math.round(size * 0.3))} />
  </span>
{:else}
  <span class="avatar" class:avatar--away={away} style:--size="{size}px" style:--hue={hue} aria-hidden="true">
    {#if picture !== null}
      <!-- A picture that comes after the disc is on show fades in over it, in its place. One
           that is there from the start is simply there. -->
      <img class="avatar__picture" src={picture} alt="" draggable="false" in:body />
    {:else}
      {initial(name)}
    {/if}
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

  .avatar__picture {
    width: 100%;
    height: 100%;
    border-radius: 50%;
    object-fit: cover;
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
