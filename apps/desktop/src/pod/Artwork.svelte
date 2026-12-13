<!-- <wtl> project: orca | file: apps/desktop/src/pod/Artwork.svelte | author: watchthelight </wtl> -->
<!-- The cover of the track that plays, filling whatever holds it. The holder is positioned
     and clips. A new cover fades in over the one before, so a change of track never passes
     through an empty frame, and where a track has no cover nothing is drawn at all. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { prepare, type ArtSource } from "../lib/art";
  import { underFor } from "../lib/artwork";
  import type { PodView } from "../lib/pod";

  let { view, art }: { view: PodView; art: ArtSource } = $props();

  /** How long the cover of the track before may stay while the next one is fetched. */
  const LINGER_MS = 600;

  interface Picture {
    key: string;
    url: string;
    /** It belongs to the track before and is fading out while the next cover is fetched. */
    leaving?: boolean;
  }

  let picture = $state<Picture | null>(null);
  /** The cover before, kept under the new one for the length of the fade. */
  let under = $state<Picture | null>(null);

  const id = $derived(view.queue.current?.id ?? null);

  $effect(() => {
    const key = id;
    const source = art;
    const current = untrack(() => view.queue.current);
    if (key === null || current === null) {
      picture = null;
      under = null;
      return;
    }
    let stale = false;
    let gone: ReturnType<typeof setTimeout> | undefined;
    const linger = setTimeout(() => {
      // The cover of the track before does not stand for this one any longer than this. It
      // fades out rather than vanishing, and the next cover fades in when it comes.
      const shown = untrack(() => picture);
      if (!stale && shown !== null && shown.key !== key) picture = { ...shown, leaving: true };
    }, LINGER_MS);
    void source.current(current).then(async (url) => {
      if (stale) return;
      const ready = url === null ? null : await prepare(url);
      if (stale) return;
      if (url === null || ready === null) {
        picture = null;
        under = null;
        return;
      }
      under = untrack(() => picture);
      picture = { key, url };
      const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      gone = setTimeout(() => (under = null), underFor(reduced));
    });
    return () => {
      stale = true;
      clearTimeout(linger);
      clearTimeout(gone);
    };
  });
</script>

{#if under !== null}
  <img class="artwork" src={under.url} alt="" draggable="false" />
{/if}
{#if picture !== null}
  {#key picture.key}
    <img
      class="artwork artwork--in"
      class:artwork--leaving={picture.leaving === true}
      src={picture.url}
      alt=""
      draggable="false"
      onanimationend={() => (under = null)}
    />
  {/key}
{/if}

<style>
  .artwork {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .artwork--in {
    animation: artwork-in var(--t-art) var(--ease-ambient);
  }

  .artwork--leaving {
    opacity: 0;
    transition: opacity var(--t-exit) var(--ease-exit);
  }

  @keyframes artwork-in {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .artwork--in {
      animation: none;
    }

    .artwork--leaving {
      transition: none;
    }
  }
</style>
