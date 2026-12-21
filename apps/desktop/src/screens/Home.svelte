<!-- <wtl> project: orca | file: apps/desktop/src/screens/Home.svelte | author: watchthelight </wtl> -->
<!-- Home: which music player is in use, and the two ways into a Pod. Nothing else is needed to
     begin, so nothing else is here. When a Pod could not be created, the line under the two
     actions says why.

     Creating a Pod has no screen of its own. The button that was pressed carries it: a Pod that
     is there at once is simply shown, and one that takes longer than a moment (WAIT_MS) turns
     the button's label to "Connecting" where it stands, with Cancel beside it. -->
<script lang="ts">
  import { soft } from "../lib/enter";
  import { WAIT_MS } from "../lib/motion";
  import { needsRestart, type Player, type PlayerStatus } from "../lib/players";
  import { home as words } from "../strings/home";
  import { players as playerWords } from "../strings/players";
  import { pod as podWords } from "../strings/pod";
  import Swap from "../ui/Swap.svelte";
  import Icon from "../ui/Icon.svelte";
  import Installation from "../ui/Installation.svelte";
  import { friends as friendWords } from "../strings/friends";
  import PlayerSelect from "../ui/PlayerSelect.svelte";

  let {
    version,
    statuses,
    selected,
    notice,
    onselect,
    onopen,
    onrestart,
    onsettings,
    onfriends,
    oncreate,
    onjoin,
    oncancel = undefined,
    busy = false,
    creating = false,
    failure = null,
  }: {
    version: string | null;
    statuses: readonly PlayerStatus[] | null;
    selected: Player;
    notice: string | null;
    onselect: (player: Player) => void;
    onopen: (player: Player) => void;
    onrestart?: ((player: Player) => void) | undefined;
    onsettings: () => void;
    onfriends: () => void;
    oncreate: () => void;
    onjoin: () => void;
    /** Gives up the Pod that is being created. */
    oncancel?: (() => void) | undefined;
    /** The last Pod is still being closed, so the next cannot begin yet. */
    busy?: boolean;
    /** A Pod is being created and is not there yet. */
    creating?: boolean;
    /** Why the last try to create a Pod did not work, in words, or null. */
    failure?: string | null;
  } = $props();

  /** The Pod has taken long enough that the screen says it is waiting. */
  let waiting = $state(false);
  $effect(() => {
    if (!creating) {
      waiting = false;
      return;
    }
    const timer = setTimeout(() => (waiting = true), WAIT_MS);
    return () => clearTimeout(timer);
  });
</script>

<div class="home" class:home--waiting={waiting}>
  <div class="home__stack" transition:soft|global>
    <div class="home__rest" inert={creating}>
      <PlayerSelect {statuses} {selected} {onselect} {onopen} {onrestart} />
    </div>
    <div class="home__actions">
      <button
        class="button button--solid corner home__action"
        type="button"
        disabled={busy}
        aria-busy={creating}
        aria-describedby={failure !== null ? "home-failure" : undefined}
        onclick={() => {
          if (!creating) oncreate();
        }}
      >
        <span class="home__glyph"><Icon name="plus" /></span>
        <Swap text={waiting ? podWords.connecting : words.create} />
      </button>
      <button
        class="button button--line corner home__action"
        type="button"
        disabled={busy}
        onclick={() => {
          if (waiting) oncancel?.();
          else if (!creating) onjoin();
        }}
      >
        <span class="home__glyph"><Icon name="arrow-right" /></span>
        <Swap text={waiting ? podWords.cancel : words.join} />
      </button>
    </div>
    <p class="sr" role="status">{waiting ? podWords.connecting : ""}</p>
    <!-- Everything that is said about the player and about a Pod that could not be made hangs
         under the stack: lines that come and go there move neither button. -->
    <div class="home__under">
      {#if onrestart !== undefined && needsRestart(statuses, selected)}
        <p class="home__said">{playerWords.restartWhy(playerWords.names[selected])}</p>
      {/if}
      <p class="home__said" class:home__said--empty={notice === null} role="status">{notice ?? ""}</p>
      <p id="home-failure" class="home__said" class:home__said--empty={failure === null} role="status">
        {failure ?? ""}
      </p>
    </div>
  </div>

  <footer class="home__foot home__rest" inert={creating}>
    <button class="button button--quiet corner" type="button" onclick={onsettings}>
      <Icon name="settings" size={18} />
      {words.settings}
    </button>
    <button class="button button--quiet corner" type="button" onclick={onfriends}>
      <Icon name="people" size={18} />
      {friendWords.open}
    </button>
    <Installation footer />
    {#if version !== null}
      <span class="home__version">{words.running(version)}</span>
    {/if}
  </footer>
</div>

<style>
  /* The stack is centered on the window, not on the space the title bar leaves, so the bar's
     height is given back at the bottom. The footer lies over that space. */
  .home {
    position: relative;
    height: 100%;
    display: grid;
    place-items: center;
    padding-bottom: var(--bar-height);
  }

  /* The line about a failure hangs under the stack without moving it off center. */
  .home__stack {
    position: relative;
    width: 320px;
    display: grid;
    gap: var(--s6);
  }

  .home__actions {
    display: grid;
    gap: var(--s3);
  }

  .home__action {
    --r: 12px;
    height: 54px;
    font: var(--text-action);
  }

  /* The glyph keeps to the left edge and the words stay centered in the whole button. */
  .home__glyph {
    position: absolute;
    left: var(--s5);
    display: grid;
  }

  .home__under {
    position: absolute;
    top: calc(100% + var(--s4));
    width: 100%;
    display: grid;
    gap: var(--s1);
  }

  .home__said {
    font: var(--text-meta);
    text-align: center;
    user-select: text;
    -webkit-user-select: text;
  }

  .home__foot {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 var(--s5) var(--s3) var(--s3);
  }

  .home__version {
    font: var(--text-meta);
    font-variant-numeric: tabular-nums;
    color: var(--fg-soft);
  }
  /* Kept in the page while empty, so a screen reader announces the words when they come. */
  .home__said--empty {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
  }

  /* While a Pod is being made the two buttons are what matters. The rest steps back, and the
     signs on the buttons go with the words they belonged to. */
  .home__rest,
  .home__glyph {
    transition: opacity var(--t-state) var(--ease);
  }

  .home--waiting .home__rest {
    opacity: 0.45;
  }

  .home--waiting .home__glyph {
    opacity: 0;
  }

  @media (prefers-reduced-motion: reduce) {
    .home__rest,
    .home__glyph {
      transition: none;
    }
  }
</style>
