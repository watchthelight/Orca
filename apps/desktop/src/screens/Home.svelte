<!-- <wtl> project: orca | file: apps/desktop/src/screens/Home.svelte | author: watchthelight </wtl> -->
<!-- Home: which music player is in use, and the two ways into a Pod. Nothing else is needed to
     begin, so nothing else is here. An action this build cannot carry out is disabled, and the
     line under the two says so. -->
<script lang="ts">
  import type { Player, PlayerStatus } from "../lib/players";
  import { home as words } from "../strings/home";
  import Icon from "../ui/Icon.svelte";
  import PlayerSelect from "../ui/PlayerSelect.svelte";

  let {
    version,
    statuses,
    selected,
    notice,
    onselect,
    onopen,
    onsettings,
    oncreate,
    onjoin,
  }: {
    version: string | null;
    statuses: readonly PlayerStatus[] | null;
    selected: Player;
    notice: string | null;
    onselect: (player: Player) => void;
    onopen: (player: Player) => void;
    onsettings: () => void;
    /** Missing while nothing behind the button can create a Pod. */
    oncreate?: () => void;
    /** Missing while nothing behind the button can join one. */
    onjoin?: () => void;
  } = $props();

  const limited = $derived(oncreate === undefined || onjoin === undefined);
</script>

<div class="home">
  <div class="home__stack">
    <PlayerSelect {statuses} {selected} {notice} {onselect} {onopen} />
    <div class="home__actions">
      <button
        class="button button--solid corner home__action"
        type="button"
        disabled={oncreate === undefined}
        aria-describedby={limited ? "home-limit" : undefined}
        onclick={oncreate}
      >
        <span class="home__glyph"><Icon name="plus" /></span>
        {words.create}
      </button>
      <button
        class="button button--line corner home__action"
        type="button"
        disabled={onjoin === undefined}
        aria-describedby={limited ? "home-limit" : undefined}
        onclick={onjoin}
      >
        <span class="home__glyph"><Icon name="arrow-right" /></span>
        {words.join}
      </button>
    </div>
    {#if limited}
      <p id="home-limit" class="home__limit">{words.unavailable}</p>
    {/if}
  </div>

  <footer class="home__foot">
    <button class="button button--quiet corner" type="button" onclick={onsettings}>
      <Icon name="settings" size={18} />
      {words.settings}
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

  /* The limit line hangs under the stack without moving it off center. */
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

  .home__limit {
    position: absolute;
    top: calc(100% + var(--s4));
    width: 100%;
    font: var(--text-meta);
    color: var(--fg-soft);
    text-align: center;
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
</style>
