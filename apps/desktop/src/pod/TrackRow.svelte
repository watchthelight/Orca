<!-- <wtl> project: orca | file: apps/desktop/src/pod/TrackRow.svelte | author: watchthelight </wtl> -->
<!-- One track in search or in the listener's library: its cover, title and artists, and what
     can be done with it. Play next and Add put it into the Pod's queue. The heart and Add to
     playlist change the listener's own library, on their press, where it can be reached. -->
<script lang="ts">
  import Avatar from "../ui/Avatar.svelte";
  import { refKey, type Mark } from "../lib/whohas";
  import type { ArtSource } from "../lib/art";
  import type { Shelf } from "../lib/library";
  import { clock, type Hit, type Place } from "../lib/pod";
  import { library as libWords } from "../strings/library";
  import { pod as words } from "../strings/pod";
  import Cover from "../ui/Cover.svelte";
  import Icon from "../ui/Icon.svelte";
  import { rowIn } from "../lib/pages";

  let {
    hit,
    key,
    art,
    done,
    pending,
    off,
    liked,
    playlists,
    heartRoom = false,
    playlistRoom = false,
    has = null,
    hasSaid = "",
    onadd,
    onlike,
    onaddto,
  }: {
    hit: Hit;
    /** Stands for the row in the list, and for its menu. */
    key: string;
    art: ArtSource;
    /** It went into the queue from here. */
    done: boolean;
    /** It is on its way into the queue and the host has not answered for a moment. */
    pending: boolean;
    /** Why it cannot go into the queue right now, or null. */
    off: string | null;
    /** Whether the listener liked it, or null where that cannot be read. */
    liked: boolean | null;
    /** The listener's playlists that tracks can be added to, or null where there are none to reach. */
    playlists: Shelf[] | null;
    /** The heart can still come: its room is kept, so the row does not move when it does. */
    heartRoom?: boolean;
    /** The same for the way into a playlist. */
    playlistRoom?: boolean;
    /**
     * Who in the Pod can play the track, before it is queued (2.5): one mark for each person,
     * there from the first frame and filled in as the answers come. Null where nobody can be
     * asked, and then the row shows no marks.
     */
    has?: readonly Mark[] | null;
    /** The same in words. */
    hasSaid?: string;
    onadd: (place: Place) => void;
    onlike: () => void;
    onaddto: (playlist: Shelf) => void;
  } = $props();

  const menuId = $derived(`to-playlist-${key.replace(/[^A-Za-z0-9_-]/g, "-")}`);
  let menu = $state<HTMLElement | null>(null);
</script>

<li class="hit corner" use:rowIn>
  <Cover load={() => art.thumb(hit.track, hit.artwork)} key={key} />
  <span class="hit__text">
    <span class="hit__title">{hit.track.title}</span>
    <span class="hit__by">{hit.track.artists.join(", ")}</span>
  </span>
  {#if pending}
    <span class="note hit__done hit__done--pending">{words.adding}</span>
  {:else if done}
    <span class="note hit__done"><Icon name="check" size={16} />{words.added}</span>
  {/if}
    <span class="hit__actions">
    {#if playlists !== null}
      <button
        class="icon-button corner hit__icon"
        type="button"
        style:anchor-name="--{menuId}"
        popovertarget={menuId}
        aria-haspopup="menu"
        aria-label={libWords.toPlaylistNamed(hit.track.title)}
        title={libWords.toPlaylist}
      >
        <Icon name="plus" size={16} />
      </button>
      <div
        id={menuId}
        class="hit__menu surface corner"
        style:position-anchor="--{menuId}"
        popover
        role="menu"
        tabindex="-1"
        aria-label={libWords.toPlaylist}
        bind:this={menu}
      >
        <p class="hit__menu-head">{libWords.toPlaylist}</p>
        {#if playlists.length === 0}
          <p class="note hit__menu-none">{libWords.noPlaylists}</p>
        {:else}
          {#each playlists as playlist (playlist.id)}
            <button
              class="hit__menu-item corner"
              type="button"
              role="menuitem"
              onclick={() => {
                menu?.hidePopover();
                onaddto(playlist);
              }}
            >
              {playlist.name}
            </button>
          {/each}
        {/if}
      </div>
    {:else if playlistRoom}
      <span class="hit__icon hit__room" aria-hidden="true"></span>
    {/if}
    <button
      class="button button--quiet corner hit__word"
      type="button"
      aria-disabled={off !== null}
      title={off ?? undefined}
      onclick={() => onadd({ at: "next" })}
    >
      {words.playNext}
    </button>
    <button
      class="button button--line corner hit__word"
      type="button"
      aria-disabled={off !== null}
      title={off ?? undefined}
      onclick={() => onadd({ at: "end" })}
    >
      {words.add}
    </button>
  </span>
  {#if liked !== null}
    <button
      class="icon-button corner hit__icon hit__heart"
      class:hit__icon--on={liked}
      type="button"
      aria-pressed={liked}
      aria-label={liked ? libWords.unlike(hit.track.title) : libWords.like(hit.track.title)}
      title={liked ? libWords.unlike(hit.track.title) : libWords.like(hit.track.title)}
      onclick={onlike}
    >
      <Icon name={liked ? "heart-on" : "heart"} size={16} />
    </button>
  {:else if heartRoom}
    <span class="hit__icon hit__room" aria-hidden="true"></span>
  {/if}
  {#if has !== null}
    <!-- One disc for each person in the Pod: whole when their service has the track, struck
         through when it does not, faint while nothing is known. The discs keep their place,
         so an answer that comes moves nothing. They stand by the track's length, where the
         buttons that come under the pointer do not cover them. -->
    <span class="hit__has" role="img" aria-label={hasSaid} title={hasSaid} data-ref={refKey(hit.track)}>
      {#each has as mark (mark.id)}
        <span class="hit__who" data-has={mark.has}>
          <Avatar name={mark.name} hue={mark.hue} picture={mark.picture} size={18} />
        </span>
      {/each}
    </span>
  {/if}
  <span class="hit__time">{clock(hit.track.duration_ms)}</span>
</li>

<style>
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

  .hit__done--pending {
    color: var(--fg-soft);
  }

  .hit__actions {
    transition: opacity var(--t-state) var(--ease);
    display: flex;
    align-items: center;
    gap: var(--s1);
    opacity: 0;
  }

  .hit:hover .hit__actions,
  .hit:focus-within .hit__actions,
  .hit__actions:has(:popover-open) {
    opacity: 1;
  }

  /* The heart shows on hover, and a liked track keeps it in sight. */
  .hit__heart {
    transition: opacity var(--t-state) var(--ease);
    opacity: 0;
  }

  .hit:hover .hit__heart,
  .hit:focus-within .hit__heart,
  .hit__icon--on {
    opacity: 1;
  }

  .hit__icon {
    width: 28px;
    height: 28px;
  }

  /* Who in the Pod can play the track. */
  .hit__has {
    flex: none;
    display: flex;
    align-items: center;
    padding-left: 5px;
  }

  .hit__who {
    position: relative;
    display: block;
    margin-left: -5px;
    border-radius: 50%;
    /* A ring in the row's ground keeps two discs that overlap apart. */
    box-shadow: 0 0 0 1.5px var(--bg);
    transition: opacity var(--t-state) var(--ease), filter var(--t-state) var(--ease);
  }

  .hit__who[data-has="unknown"] {
    opacity: 0.28;
  }

  .hit__who[data-has="no"] {
    opacity: 0.55;
    filter: grayscale(1);
  }

  /* Struck through: the answer is a shape, and not a color alone. */
  .hit__who[data-has="no"]::after {
    content: "";
    position: absolute;
    inset: -1px;
    border-radius: 50%;
    background: linear-gradient(
      to top right,
      transparent calc(50% - 1px),
      var(--fg) calc(50% - 1px),
      var(--fg) calc(50% + 1px),
      transparent calc(50% + 1px)
    );
  }

  @media (forced-colors: active) {
    .hit__who[data-has="no"]::after {
      background: linear-gradient(
        to top right,
        transparent calc(50% - 1px),
        CanvasText calc(50% - 1px),
        CanvasText calc(50% + 1px),
        transparent calc(50% + 1px)
      );
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .hit__who {
      transition: none;
    }
  }

  /* The room of a control that has not come yet. */
  .hit__room {
    flex: none;
    display: block;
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

  /* Under the button, its right edge on the button's, and above it where there is no room below. */
  .hit__menu {
    inset: auto;
    top: anchor(bottom);
    right: anchor(right);
    position-try-fallbacks: flip-block;
    margin: var(--s1) 0 0;
    max-height: 280px;
    min-width: 200px;
    max-width: 320px;
    overflow-y: auto;
    padding: var(--s1);
  }

  .hit__menu-head {
    padding: var(--s1) var(--s2);
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .hit__menu-none {
    padding: var(--s2);
  }

  .hit__menu-item {
    --r: var(--r-row);
    border: 0;
    background: transparent;
    display: block;
    width: 100%;
    padding: var(--s2);
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: var(--text-body);
    color: var(--fg);
  }

  .hit__menu-item:hover,
  .hit__menu-item:focus-visible {
    background: var(--wash);
  }

  @media (prefers-reduced-motion: reduce) {
    .hit,
    .hit__actions,
    .hit__heart {
      transition: none;
    }
  }
</style>
