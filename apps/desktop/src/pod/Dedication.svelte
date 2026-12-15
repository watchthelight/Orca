<!-- <wtl> project: orca | file: apps/desktop/src/pod/Dedication.svelte | author: watchthelight </wtl> -->
<!-- The note on a track, shown to everyone for six seconds when that track starts (Orca 2.1).
     A note that was showing goes when the next track starts. -->
<script lang="ts">
  import { soft } from "../lib/enter";
  import type { PodView } from "../lib/pod";
  import { pod as words } from "../strings/pod";

  let { view }: { view: PodView } = $props();

  const SHOW_MS = 6000;
  let shown = $state<{ id: string; name: string; note: string } | null>(null);
  let seen: string | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    const item = view.queue.current;
    const id = item?.id ?? null;
    if (id === seen) return;
    seen = id;
    if (timer !== null) clearTimeout(timer);
    timer = null;
    const note = item?.note ?? null;
    if (item === null || note === null || note === "") {
      shown = null;
      return;
    }
    const by = [view.host, ...view.guests].find((p) => p !== null && p.id === item.added_by);
    shown = { id: item.id, name: by?.name ?? "", note };
    timer = setTimeout(() => {
      shown = null;
      timer = null;
    }, SHOW_MS);
  });

  $effect(() => () => {
    if (timer !== null) clearTimeout(timer);
  });
</script>

<div class="dedication" aria-live="polite">
  {#if shown !== null}
    {#key shown.id}
      <p class="dedication__card corner" transition:soft>
        <span class="dedication__from">{words.note.from(shown.name)}</span>
        <span class="dedication__note">{shown.note}</span>
      </p>
    {/key}
  {/if}
</div>

<style>
  .dedication {
    min-height: 0;
  }

  .dedication__card {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--s2) var(--s3);
    background: var(--rule-soft);
    border: 1px solid var(--rule-soft);
    -webkit-backdrop-filter: blur(16px);
    backdrop-filter: blur(16px);
  }

  .dedication__from {
    color: var(--fg-soft);
    font: var(--text-meta);
  }

  .dedication__note {
    color: var(--fg);
    overflow-wrap: anywhere;
  }
</style>
