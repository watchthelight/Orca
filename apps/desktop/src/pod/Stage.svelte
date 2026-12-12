<!-- <wtl> project: orca | file: apps/desktop/src/pod/Stage.svelte | author: watchthelight </wtl> -->
<!-- The track that plays: its cover, sharp and large, its title and who made it. Where a track
     has no cover there is a quiet tile, never an invented picture. Under the names stands the
     one thing that is wrong on this side, when something is. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { prepare, type ArtSource } from "../lib/art";
  import type { PodView, Refusal } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { pod as words } from "../strings/pod";

  let {
    view,
    art,
    link,
    onopenplayer,
    onrefused,
  }: {
    view: PodView;
    art: ArtSource;
    link: PodLink;
    /** Starts the music player. Missing where that cannot be done. */
    onopenplayer?: (() => void) | undefined;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  /** How long the cover of the track before may stay while the next one is fetched. */
  const LINGER_MS = 600;

  interface Picture {
    key: string;
    url: string;
  }

  let picture = $state<Picture | null>(null);
  /** The cover before, kept under the new one for the length of the fade. */
  let under = $state<Picture | null>(null);

  const item = $derived(view.queue.current);
  const id = $derived(item?.id ?? null);
  const failure = $derived(view.playback.failure);
  const independent = $derived(view.player.follow === "independent");
  const absent = $derived(view.player.state === "absent" && view.stage !== "connecting");
  const service = $derived(words.services[view.player.provider]);
  const trouble = $derived.by(() => {
    if (absent) return words.playerAbsent(service);
    if (item === null) return null;
    if (independent || failure === "independent") return words.loadFailures.independent;
    if (failure === "unavailable") {
      return words.unavailableOn(words.services[view.player.provider]);
    }
    if (failure !== null) return words.loadFailures[failure];
    if (view.player.preview) return words.preview;
    return null;
  });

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
    const linger = setTimeout(() => {
      if (!stale && untrack(() => picture)?.key !== key) picture = null;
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
    });
    return () => {
      stale = true;
      clearTimeout(linger);
    };
  });

  async function ask(command: Parameters<PodLink["send"]>[0]): Promise<void> {
    const refusal = await link.send(command);
    if (refusal !== null) onrefused(refusal);
  }
</script>

<section class="stage" aria-live="polite">
  <div class="stage__frame">
    <div class="stage__art corner" class:stage__art--empty={item === null}>
      {#if under !== null}
        <img class="stage__picture" src={under.url} alt="" draggable="false" />
      {/if}
      {#if picture !== null}
        {#key picture.key}
          <img
            class="stage__picture stage__picture--in"
            src={picture.url}
            alt=""
            draggable="false"
            onanimationend={() => (under = null)}
          />
        {/key}
      {/if}
    </div>
  </div>

  <div class="stage__names" class:stage__names--trouble={trouble !== null}>
    {#if item === null}
      <h1 class="stage__title stage__title--idle">{words.nothingPlaying}</h1>
      {#if trouble !== null}
        <p class="stage__trouble" role="status">
          <span>{trouble}</span>
          {#if onopenplayer !== undefined}
            <button class="button button--line corner stage__fix" type="button" onclick={onopenplayer}>
              {words.openPlayer(service)}
            </button>
          {/if}
        </p>
      {/if}
    {:else}
      <h1 class="stage__title">
        {item.track.title}
        {#if item.track.version !== null}
          <span class="stage__version">{item.track.version}</span>
        {/if}
      </h1>
      <p class="stage__by">{item.track.artists.join(", ")}</p>
      {#if trouble !== null}
        <p class="stage__trouble" role="status">
          <span>{trouble}</span>
          {#if absent}
            {#if onopenplayer !== undefined}
              <button class="button button--line corner stage__fix" type="button" onclick={onopenplayer}>
                {words.openPlayer(service)}
              </button>
            {/if}
          {:else if independent}
            <button
              class="button button--line corner stage__fix"
              type="button"
              onclick={() => void ask({ do: "follow", on: true })}
            >
              {words.follow}
            </button>
          {:else if failure !== null && failure !== "unavailable"}
            <button
              class="button button--line corner stage__fix"
              type="button"
              onclick={() => void ask({ do: "resync" })}
            >
              {words.resync}
            </button>
          {/if}
        </p>
      {/if}
    {/if}
  </div>
</section>

<style>
  /* The names keep the same room under the cover whatever they say, so a long title or a
     line about trouble moves nothing. */
  .stage {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr) 98px;
    gap: var(--s5);
  }

  /* The cover is the largest square the space allows. */
  .stage__frame {
    container-type: size;
    min-height: 0;
    display: grid;
    align-items: end;
  }

  .stage__art {
    --r: var(--r-art);
    position: relative;
    width: min(100cqw, 100cqh);
    aspect-ratio: 1;
    overflow: hidden;
    background: var(--wash-strong);
    box-shadow: 0 18px 48px var(--shadow);
  }

  /* Nothing is on: the place of the cover is kept, as an outline and no more. */
  .stage__art--empty {
    background: none;
    border: 1px dashed var(--rule);
    box-shadow: none;
  }

  .stage__picture {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .stage__picture--in {
    animation: stage-in var(--t-art) linear;
  }

  @keyframes stage-in {
    from {
      opacity: 0;
    }
  }

  .stage__names {
    min-width: 0;
    display: grid;
    align-content: start;
    gap: var(--s1);
    user-select: text;
    -webkit-user-select: text;
  }

  /* The strongest text on the screen while something plays. */
  .stage__title {
    font: 350 30px/36px var(--font-display);
    letter-spacing: -0.01em;
    overflow: hidden;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .stage__title--idle {
    color: var(--fg-soft);
  }

  .stage__names--trouble .stage__title {
    -webkit-line-clamp: 1;
    line-clamp: 1;
  }

  .stage__version {
    color: var(--fg-soft);
  }

  .stage__by {
    font: 400 15px/22px var(--font-ui);
    color: var(--fg-soft);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .stage__trouble {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin-top: var(--s1);
    font: var(--text-body);
  }

  .stage__fix {
    height: 28px;
    padding: 0 var(--s3);
    font: var(--text-meta);
    font-weight: 600;
    user-select: none;
    -webkit-user-select: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .stage__picture--in {
      animation: none;
    }
  }
</style>
