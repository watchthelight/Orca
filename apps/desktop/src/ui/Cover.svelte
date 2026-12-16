<!-- <wtl> project: orca | file: apps/desktop/src/ui/Cover.svelte | author: watchthelight </wtl> -->
<!-- A small cover in a row. Where there is no picture there is a quiet tile, never a made-up
     one. The picture is asked for once per address and shown when it has arrived. A picture
     that cannot be drawn gives the tile back and is asked for once more: the browser's own
     broken picture is never on show. -->
<script lang="ts">
  import { untrack } from "svelte";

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
  /** The key's value. A row passes `key={item.id}`, which reads as changed whenever the list
   *  brings a new `item` object, about once a second; a derived value changes only when the
   *  text does, so the picture is not taken away and faded in again for the same track. */
  const wantedKey = $derived(key);

  // Only a new key asks again. The loader is a new function at every update of the list, and
  // following it made each row fetch its picture again about once a second.
  // A picture that did not come is asked for again a little later, twice: the first ask can
  // go out before the service or the shell's cover fetch is ready.
  const AGAIN_MS = [1500, 4000];

  /** What to do when the picture on show cannot be drawn. */
  let undrawn: (() => void) | null = null;

  $effect(() => {
    const wanted = wantedKey;
    src = null;
    let stale = false;
    let askedAgain = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ask = (tries: number): void => {
      void untrack(() => load()).then((url) => {
        if (stale || wanted !== untrack(() => wantedKey)) return;
        if (url !== null) src = url;
        else if (tries < AGAIN_MS.length) timer = setTimeout(() => ask(tries + 1), AGAIN_MS[tries]);
      });
    };
    ask(0);
    undrawn = () => {
      if (stale) return;
      src = null;
      if (askedAgain) return;
      askedAgain = true;
      ask(AGAIN_MS.length);
    };
    return () => {
      stale = true;
      undrawn = null;
      clearTimeout(timer);
    };
  });
</script>

<span class="cover corner" style:--size="{size}px">
  {#if src !== null}
    <img class="cover__picture" {src} alt="" draggable="false" onerror={() => undrawn?.()} />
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

  /* A picture that arrives after its row fades in, so the tile does not flash to it. */
  .cover__picture {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: opacity var(--t-state) var(--ease-ambient);
  }

  @starting-style {
    .cover__picture {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .cover__picture {
      transition: none;
    }
  }
</style>
