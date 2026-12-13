<!-- <wtl> project: orca | file: apps/desktop/src/pod/AddTracks.svelte | author: watchthelight </wtl> -->
<!-- Adding tracks: one field that takes a search text or a pasted track link, and what the
     catalog found for it. It stands where the queue stands, and goes away when it is closed. -->
<script lang="ts">
  import { onMount } from "svelte";
  import type { ArtSource } from "../lib/art";
  import { clock, type Hit, type Place, type Reach, type Refusal } from "../lib/pod";
  import { findFailure, type PodLink } from "../lib/session.svelte";
  import { pod as words } from "../strings/pod";
  import Cover from "../ui/Cover.svelte";
  import Icon from "../ui/Icon.svelte";

  let {
    reach,
    art,
    link,
    off,
    onclose,
    onrefused,
  }: {
    reach: Reach | null;
    art: ArtSource;
    link: PodLink;
    /** Why nothing can be added from here right now, or null. */
    off: string | null;
    onclose: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  /** How long the field has to rest before a search goes out. */
  const REST_MS = 280;

  let field = $state<HTMLInputElement | null>(null);
  let text = $state("");
  let hits = $state.raw<Hit[] | null>(null);
  /** The text the results on show were found for. */
  let shownFor = $state("");
  let busy = $state(false);
  let notice = $state<string | null>(null);
  /** Ids of results that went into the queue, so the row can say so. */
  let added = $state<string[]>([]);
  let asked = 0;

  const canSearch = $derived(reach !== null && reach.search !== null);
  const hint = $derived.by(() => {
    if (reach === null) return null;
    if (reach.search === null) return words.noCatalog;
    if (reach.search !== reach.provider) return words.searchOn(words.services[reach.search]);
    return null;
  });

  function looksLikeLink(value: string): boolean {
    return /^(https?:\/\/|spotify:|tidal:)/i.test(value);
  }

  function idOf(hit: Hit): string {
    const ref = hit.track.refs[0];
    return ref === undefined ? hit.track.title : `${ref.provider}:${ref.id}`;
  }

  async function look(value: string): Promise<void> {
    const query = value.trim();
    const mine = ++asked;
    notice = null;
    if (query === "") {
      hits = null;
      busy = false;
      return;
    }
    busy = true;
    try {
      let found: Hit[];
      if (looksLikeLink(query)) {
        const linked = await link.link(query);
        found = linked.found === null ? [] : [linked.found];
        if (mine === asked && linked.found === null) notice = words.linkNeedsCatalog;
      } else if (canSearch) {
        found = await link.search(query);
      } else {
        found = [];
        notice = words.noCatalog;
      }
      // An answer for an earlier text is dropped.
      if (mine === asked) {
        hits = found;
        shownFor = query;
      }
    } catch (error) {
      if (mine === asked) {
        hits = null;
        notice = words.findFailure(findFailure(error));
      }
    } finally {
      if (mine === asked) busy = false;
    }
  }

  $effect(() => {
    const value = text;
    const timer = setTimeout(() => void look(value), REST_MS);
    return () => clearTimeout(timer);
  });

  /** The results on show belong to another text than the one in the field: from the first
   * keystroke, during the rest before the search and while it runs. They cannot be added. */
  const stale = $derived(busy || text.trim() !== shownFor);

  /** What the one status line says: a failure, the search under way, or no tracks. */
  const status = $derived(
    notice ?? (busy ? words.searching : hits !== null && hits.length === 0 ? words.noResults : ""),
  );

  async function add(hit: Hit, place: Place): Promise<void> {
    // Results of an older text stay on show while a new search runs, and are not added then.
    if (off !== null || stale) return;
    const refusal = await link.send({ do: "add", tracks: [hit.track], place });
    if (refusal !== null) onrefused(refusal);
    else added = [...added, idOf(hit)];
  }

  onMount(() => field?.focus());
</script>

<section class="add" aria-labelledby="add-title">
  <header class="add__head">
    <button
      class="icon-button corner"
      type="button"
      aria-label={words.close}
      title={words.close}
      onclick={onclose}
    >
      <Icon name="arrow-left" />
    </button>
    <h2 id="add-title" class="add__title">{words.addTracks}</h2>
  </header>

  <div class="add__entry">
    <span class="add__glass"><Icon name="search" size={18} /></span>
    <input
      class="field corner add__field"
      type="text"
      spellcheck="false"
      autocomplete="off"
      aria-label={words.searchField}
      placeholder={words.searchField}
      bind:this={field}
      bind:value={text}
      onkeydown={(event) => {
        if (event.key === "Escape") onclose();
      }}
    />
  </div>
  {#if hint !== null}
    <p class="note add__hint">{hint}</p>
  {/if}

  <div class="add__results" aria-busy={busy}>
    <!-- Always there, so a change of its words is announced. -->
    <p class="note add__state" class:add__state--empty={status === ""} role="status">{status}</p>
    {#if notice === null && hits !== null && hits.length > 0}
      <ul class="add__list" class:add__list--stale={stale}>
        {#each hits as hit (idOf(hit))}
          {@const done = added.includes(idOf(hit))}
          <li class="hit corner">
            <Cover load={() => art.thumb(hit.track, hit.artwork)} key={idOf(hit)} />
            <span class="hit__text">
              <span class="hit__title">{hit.track.title}</span>
              <span class="hit__by">{hit.track.artists.join(", ")}</span>
            </span>
            {#if done}
              <span class="note hit__done"><Icon name="check" size={16} />{words.added}</span>
            {/if}
            <span class="hit__actions">
              <button
                class="button button--quiet corner hit__word"
                type="button"
                aria-disabled={off !== null || stale}
                title={off ?? undefined}
                onclick={() => void add(hit, { at: "next" })}
              >
                {words.playNext}
              </button>
              <button
                class="button button--line corner hit__word"
                type="button"
                aria-disabled={off !== null || stale}
                title={off ?? undefined}
                onclick={() => void add(hit, { at: "end" })}
              >
                {words.add}
              </button>
            </span>
            <span class="hit__time">{clock(hit.track.duration_ms)}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</section>

<style>
  .add {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: auto auto auto minmax(0, 1fr);
  }

  .add__head {
    display: flex;
    align-items: center;
    gap: var(--s1);
    height: 40px;
    margin-left: calc(-1 * var(--s1));
  }

  .add__title {
    font: var(--text-heading);
  }

  .add__entry {
    position: relative;
    margin: var(--s2) var(--s1) 0 var(--s2);
  }

  .add__glass {
    position: absolute;
    inset: 0 auto 0 var(--s3);
    display: grid;
    place-items: center;
    color: var(--fg-soft);
    pointer-events: none;
  }

  .add__field {
    height: 40px;
    padding-left: calc(var(--s3) + 18px + var(--s2));
  }

  .add__hint {
    margin: var(--s2) var(--s2) 0;
  }

  .add__results {
    min-height: 0;
    margin-top: var(--s3);
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--rule) transparent;
  }

  .add__state {
    padding: var(--s2);
    user-select: text;
    -webkit-user-select: text;
  }

  /* Kept in place for the screen reader, out of the way for the eye. */
  .add__state--empty {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    padding: 0;
  }

  /* Results that are being replaced dim, and come back as the new ones arrive. */
  .add__list {
    transition: opacity var(--t-state) var(--ease);
  }

  .add__list--stale {
    opacity: 0.55;
  }

  @media (prefers-reduced-motion: reduce) {
    .add__list,
    .hit,
    .hit__actions {
      transition: none;
    }
  }

  .hit {
    transition: background-color var(--t-press) var(--ease), color var(--t-press) var(--ease);
    --r: var(--r-row);
    display: flex;
    align-items: center;
    gap: var(--s3);
    height: 56px;
    padding: 0 var(--s2);
  }

  .hit:hover,
  .hit:focus-within {
    background: var(--wash);
  }

  .hit__text {
    flex: 1;
    min-width: 0;
    display: grid;
  }

  .hit__title,
  .hit__by {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hit__title {
    font: var(--text-strong);
    font-weight: 500;
  }

  .hit__by {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .hit__done {
    display: flex;
    align-items: center;
    gap: var(--s1);
  }

  .hit__actions {
    transition: opacity var(--t-state) var(--ease);
    display: flex;
    align-items: center;
    gap: var(--s1);
    opacity: 0;
  }

  .hit:hover .hit__actions,
  .hit:focus-within .hit__actions {
    opacity: 1;
  }

  .hit__word {
    height: 28px;
    padding: 0 var(--s3);
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg);
  }

  .hit__time {
    width: 40px;
    font: var(--text-meta);
    font-variant-numeric: tabular-nums;
    color: var(--fg-soft);
    text-align: right;
  }
</style>
