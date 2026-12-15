<!-- <wtl> project: orca | file: apps/desktop/src/pod/Stage.svelte | author: watchthelight </wtl> -->
<!-- The track that plays: its cover, sharp and large, its title and who made it. Where a track
     has no cover there is a quiet tile, never an invented picture. Under the names stands the
     one thing that is wrong on this side, when something is. -->
<script lang="ts">
  import type { ArtSource } from "../lib/art";
  import { body } from "../lib/enter";
  import type { PodView, Refusal } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { troubleOf } from "../lib/standing";
  import { pod as words } from "../strings/pod";
  import Artwork from "./Artwork.svelte";
  import Dedication from "./Dedication.svelte";
  import Like from "./Like.svelte";
  import Reactions from "./Reactions.svelte";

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

  const item = $derived(view.queue.current);
  const failure = $derived(view.playback.failure);
  const independent = $derived(view.player.follow === "independent");
  const absent = $derived(view.player.state === "absent" && view.stage !== "connecting");
  const service = $derived(words.services[view.player.provider]);
  const trouble = $derived(troubleOf(view));

  async function ask(command: Parameters<PodLink["send"]>[0]): Promise<void> {
    const refusal = await link.send(command);
    if (refusal !== null) onrefused(refusal);
  }
</script>

<section class="stage" aria-live="polite">
  <div class="stage__frame">
    <div class="stage__art corner" class:stage__art--empty={item === null}>
      <Artwork {view} {art} />
    </div>
  </div>

  <div class="stage__names" class:stage__names--trouble={trouble !== null}>
    <!-- The title and the artist change as one, where they stand: the new words are there at
         once and the old ones fade over them, out of the way of the layout. Another change
         before that is over takes the old ones away at once. The end of the last track is
         the same one crossing, to "Nothing is playing", and that keeps the room of a byline
         and of the reactions, so the cover does not grow by 16 px as the music stops. -->
    <div class="stage__cross">
      {#key item === null ? "" : `${item.track.title}\n${item.track.version ?? ""}\n${item.track.artists.join(", ")}`}
        <div
          class="stage__who"
          transition:body
          onoutrostart={(event) => {
            const going = event.currentTarget;
            for (const old of going.parentElement?.querySelectorAll<HTMLElement>(".stage__who[inert]") ?? []) {
              if (old !== going) old.style.display = "none";
            }
          }}
        >
          {#if item === null}
            <h1 class="stage__title stage__title--idle">{words.nothingPlaying}</h1>
            <div class="stage__byline" aria-hidden="true"></div>
          {:else}
            <h1 class="stage__title" title={item.track.title}>
              {item.track.title}
              {#if item.track.version !== null}
                <span class="stage__version">{item.track.version}</span>
              {/if}
            </h1>
            <div class="stage__byline">
              <p class="stage__by" title={item.track.artists.join(", ")}>{item.track.artists.join(", ")}</p>
              <Like provider={view.player.provider} id={item.mine.id ?? null} title={item.track.title} />
            </div>
          {/if}
        </div>
      {/key}
    </div>
    {#if item === null}
      <div class="stage__room" aria-hidden="true"></div>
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
      <Reactions {view} {link} {onrefused} />
      <Dedication {view} />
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
  /* The names keep at least their room under the cover, so a short title moves nothing, and
     grow at the cover's expense when a larger window sets them larger or a trouble line wraps.
     The type scales with the stage's width (cqi), between the Windows type ramp's Title and
     Title large. */
  .stage {
    container-type: inline-size;
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr) minmax(98px, auto);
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

  /* Nothing is on: the place of the cover is kept as a faint, flat tint. No border: an outline
     read as something to press, and the action is Add tracks in the queue. */
  .stage__art--empty {
    background: var(--wash);
    box-shadow: none;
  }

  .stage__names {
    min-width: 0;
    display: grid;
    align-content: start;
    gap: var(--s1);
    user-select: text;
    -webkit-user-select: text;
  }

  .stage__cross {
    position: relative;
    min-width: 0;
    display: grid;
  }

  .stage__who {
    min-width: 0;
    display: grid;
    gap: var(--s1);
  }

  /* The room of the reactions while nothing plays, and of the gap before the dedication,
     whose element is there with or without one. */
  .stage__room {
    height: calc(32px + var(--s1));
  }

  /* The words that leave lie over the new ones and take no room (Svelte marks what leaves as
     inert): the layout is the new words' from the first frame. */
  .stage__who:global([inert]) {
    position: absolute;
    inset: 0 0 auto;
  }

  /* The strongest text on the screen while something plays. */
  /* The artist and the heart start where the title does. The line is as high as the heart
     whether the track has one or not: without that a track with no heart made the line 11 px
     lower, the cover 11 px larger and the title 11 px further down. */
  .stage__byline {
    display: flex;
    align-items: center;
    justify-content: start;
    gap: var(--s2);
    min-width: 0;
    min-height: 32px;
  }

  .stage__byline .stage__by {
    min-width: 0;
    margin: 0;
  }

  .stage__title {
    font: var(--text-title);
    letter-spacing: var(--track-title);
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
    font: var(--text-subtitle);
    color: var(--fg-soft);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .stage__trouble {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    row-gap: var(--s1);
    gap: var(--s3);
    margin-top: var(--s1);
    font: var(--text-body);
  }

  .stage__fix {
    flex: none;
    white-space: nowrap;
    height: 28px;
    padding: 0 var(--s3);
    font: var(--text-meta);
    font-weight: 600;
    user-select: none;
    -webkit-user-select: none;
  }
</style>
