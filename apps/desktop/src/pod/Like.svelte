<!-- <wtl> project: orca | file: apps/desktop/src/pod/Like.svelte | author: watchthelight </wtl> -->
<!-- A heart for the track that plays: liking it puts it in the listener's own liked songs on
     their own service, on their press only: Spotify through its own app (decision 0015), TIDAL
     through its web API. Where that cannot work the heart stays, disabled, and says why. -->
<script lang="ts">
  import { isLibraryFailure, type LibraryFailure } from "../lib/library";
  import type { Player } from "../lib/players";
  import { libraryLike, libraryLiked, libraryState } from "../lib/shell";
  import { like as words } from "../strings/like";
  import { confirm as felt } from "../strings/confirm";
  import Confirm from "../ui/Confirm.svelte";
  import Icon from "../ui/Icon.svelte";

  let {
    provider,
    id,
    title,
  }: {
    provider: string;
    /** The track's id in the listener's catalog, or null while it is not found. */
    id: string | null;
    title: string;
  } = $props();

  const player = $derived<Player | null>(provider === "spotify" || provider === "tidal" ? provider : null);
  let liked = $state(false);
  /** Why the heart cannot be used, or null when it can. */
  let blocked = $state<string | null>(null);
  let busy = $state(false);
  let notice = $state<string | null>(null);
  /** The last like or unlike that went through, felt beside the heart. */
  let success = $state<{ said: string | null; stamp: number }>({ said: null, stamp: 0 });

  function why(error: unknown): string {
    const failure: LibraryFailure = isLibraryFailure(error) ? error : { kind: "failed", detail: String(error) };
    return words.failure(failure, player ?? "spotify");
  }

  $effect(() => {
    const wanted = player;
    const track = id;
    liked = false;
    notice = null;
    blocked = null;
    if (wanted === null || track === null) return;
    let stale = false;
    void (async () => {
      try {
        const state = await libraryState(wanted);
        if (stale) return;
        if (!state.signed_in) {
          blocked = state.through_player ? words.playerClosed(wanted) : words.notSignedIn(wanted);
        }
        else if (state.sign_in_again) blocked = words.signInAgain(wanted);
        else {
          const [on] = await libraryLiked(wanted, [track]);
          if (!stale) liked = on === true;
        }
      } catch (error) {
        if (!stale) blocked = why(error);
      }
    })();
    return () => {
      stale = true;
    };
  });

  async function toggle(): Promise<void> {
    if (player === null || id === null || blocked !== null || busy) return;
    busy = true;
    notice = null;
    const want = !liked;
    try {
      await libraryLike(player, id, want);
      liked = want;
      success = { said: want ? felt.liked : felt.unliked, stamp: success.stamp + 1 };
    } catch (error) {
      notice = why(error);
    }
    busy = false;
  }
</script>

{#if player !== null && id !== null}
  <button
    class="icon-button corner like"
    class:like--on={liked}
    type="button"
    aria-pressed={liked}
    aria-label={liked ? words.unlike(title) : words.like(title)}
    title={blocked ?? notice ?? (liked ? words.unlike(title) : words.like(title))}
    disabled={blocked !== null || busy}
    onclick={() => void toggle()}
  >
    <Icon name={liked ? "heart-on" : "heart"} size={20} />
    {#if success.stamp > 0 && liked}
      {#key success.stamp}<span class="like__ring" aria-hidden="true"></span>{/key}
    {/if}
  </button>
  <Confirm said={success.said} stamp={success.stamp} />
  {#if notice !== null}
    <span class="like__notice" role="status">{notice}</span>
  {/if}
{/if}

<style>
  .like {
    flex: none;
    position: relative;
  }

  /* A like that went through: one soft ring leaves the heart and fades while the word holds. */
  .like__ring {
    position: absolute;
    inset: 4px;
    border-radius: 50%;
    border: 1.5px solid currentColor;
    pointer-events: none;
    animation: like-ring var(--t-hold) var(--ease-enter) both;
  }

  @keyframes like-ring {
    from {
      opacity: 0.5;
      transform: scale(0.97);
    }
    to {
      opacity: 0;
      transform: scale(1.7);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .like__ring {
      animation: none;
      opacity: 0;
    }
  }
  .like__notice {
    color: var(--fg-soft);
    font: var(--text-meta);
  }
</style>
