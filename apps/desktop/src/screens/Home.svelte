<!-- <wtl> project: orca | file: apps/desktop/src/screens/Home.svelte | author: watchthelight </wtl> -->
<!-- Home: which music player is in use, and the two ways into a Pod. Nothing else is needed to
     begin, so nothing else is here. When a Pod could not be created, the line under the two
     actions says why. -->
<script lang="ts">
  import type { Player, PlayerStatus } from "../lib/players";
  import { home as words } from "../strings/home";
  import Icon from "../ui/Icon.svelte";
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
    busy = false,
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
    /** The last Pod is still being closed, so the next cannot begin yet. */
    busy?: boolean;
    /** Why the last try to create a Pod did not work, in words, or null. */
    failure?: string | null;
  } = $props();
</script>

<div class="home">
  <div class="home__stack">
    <PlayerSelect {statuses} {selected} {notice} {onselect} {onopen} {onrestart} />
    <div class="home__actions">
      <button
        class="button button--solid corner home__action"
        type="button"
        disabled={busy}
        aria-describedby={failure !== null ? "home-failure" : undefined}
        onclick={oncreate}
      >
        <span class="home__glyph"><Icon name="plus" /></span>
        {words.create}
      </button>
      <button
        class="button button--line corner home__action"
        type="button"
        disabled={busy}
        onclick={onjoin}
      >
        <span class="home__glyph"><Icon name="arrow-right" /></span>
        {words.join}
      </button>
    </div>
    <p id="home-failure" class="home__failure" class:home__failure--empty={failure === null} role="status">
      {failure ?? ""}
    </p>
  </div>

  <footer class="home__foot">
    <button class="button button--quiet corner" type="button" onclick={onsettings}>
      <Icon name="settings" size={18} />
      {words.settings}
    </button>
    <button class="button button--quiet corner" type="button" onclick={onfriends}>
      <Icon name="people" size={18} />
      {friendWords.open}
    </button>
    {#if version !== null}
      <span class="home__version">{version}</span>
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

  .home__failure {
    position: absolute;
    top: calc(100% + var(--s4));
    width: 100%;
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
  .home__failure--empty {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
