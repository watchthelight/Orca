<!-- <wtl> project: orca | file: apps/desktop/src/ui/Cover.svelte | author: watchthelight </wtl> -->
<!-- A small cover in a row. Where there is no picture there is a quiet tile, never a made-up
     one. The picture is asked for once per address and shown when it has arrived. -->
<script lang="ts">
  let {
    load,
    key,
    size = 40,
  }: {
    /** Fetches the picture, or resolves to null when there is none. */
    load: () => Promise<string | null>;
    /** Changes when another picture is wanted. */
    key: string;
    size?: number;
  } = $props();

  let src = $state<string | null>(null);

  $effect(() => {
    const wanted = key;
    src = null;
    let stale = false;
    void load().then((url) => {
      if (!stale && wanted === key) src = url;
    });
    return () => {
      stale = true;
    };
  });
</script>

<span class="cover corner" style:--size="{size}px">
  {#if src !== null}
    <img class="cover__picture" {src} alt="" draggable="false" />
  {/if}
</span>

<style>
  .cover {
    --r: var(--r-thumb);
    flex: none;
    display: block;
    width: var(--size);
    height: var(--size);
    overflow: hidden;
    background: var(--wash-strong);
  }

  .cover__picture {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
