<!-- <wtl> project: orca | file: apps/desktop/src/ui/PlayerSelect.svelte | author: watchthelight </wtl> -->
<!-- The music player choice: one row that names the player in use and says where it stands, and
     a menu with both players behind it. What it says about a player is what the shell read
     from Windows a moment ago. -->
<script lang="ts">
  import {
    needsRestart,
    players as all,
    presenceOf,
    type Player,
    type PlayerStatus,
  } from "../lib/players";
  import { players as words } from "../strings/players";
  import Icon from "./Icon.svelte";
  import ProviderMark from "./ProviderMark.svelte";
  import Swap from "./Swap.svelte";

  let {
    statuses,
    selected,
    onselect,
    onopen,
    onrestart,
  }: {
    /** Null until the first reading, and when a reading failed. */
    statuses: readonly PlayerStatus[] | null;
    selected: Player;
    onselect: (player: Player) => void;
    onopen: (player: Player) => void;
    /** Close the player and start it with the port Orca loads exact tracks through. */
    onrestart?: ((player: Player) => void) | undefined;
  } = $props();

  let menu = $state<HTMLElement | null>(null);
  let open = $state(false);

  /** What can be done about the chosen player from here, if anything. */
  const action = $derived(
    presenceOf(statuses, selected) === "not_running"
      ? "open"
      : onrestart !== undefined && needsRestart(statuses, selected)
        ? "restart"
        : null,
  );

  function stateOf(player: Player): string {
    const presence = presenceOf(statuses, player);
    return presence === null ? "" : words.presence[presence];
  }

  function hintOf(player: Player): string | undefined {
    return presenceOf(statuses, player) === "running"
      ? words.noSession(words.names[player])
      : undefined;
  }

  function items(): HTMLElement[] {
    return Array.from(menu?.querySelectorAll<HTMLElement>('[role="menuitemradio"]') ?? []);
  }

  function toggled(event: ToggleEvent): void {
    open = event.newState === "open";
    if (open) items()[all.indexOf(selected)]?.focus();
  }

  function keyed(event: KeyboardEvent): void {
    const list = items();
    const at = list.indexOf(document.activeElement as HTMLElement);
    let to = -1;
    if (event.key === "ArrowDown") to = (at + 1) % list.length;
    else if (event.key === "ArrowUp") to = (at - 1 + list.length) % list.length;
    else if (event.key === "Home") to = 0;
    else if (event.key === "End") to = list.length - 1;
    if (to < 0) return;
    event.preventDefault();
    list[to]?.focus();
  }

  function pick(player: Player): void {
    onselect(player);
    menu?.hidePopover();
  }
</script>

<div class="player">
  <button
    class="player__pick corner"
    type="button"
    popovertarget="player-menu"
    aria-haspopup="menu"
    aria-expanded={open}
  >
    <span class="sr">{words.label}</span>
    <ProviderMark player={selected} />
    <!-- The name and the state change where they stand, the old words crossing the new. -->
    <span class="player__text" class:player__text--short={action !== null}>
      <span class="player__name"><Swap start text={words.names[selected]} /></span>
      <span class="player__state" title={hintOf(selected)}><Swap start text={stateOf(selected)} /></span>
    </span>
    <Icon name="chevron-down" />
  </button>
  <!-- What can be done about the player stands on its row, beside its name: a line of its own
       under the row pushed Create a Pod down by 18 px whenever it came. -->
  {#if action === "open"}
    <button
      class="button button--quiet corner player__act"
      type="button"
      aria-label={words.open(words.names[selected])}
      onclick={() => onopen(selected)}
    >
      {words.openShort}
    </button>
  {:else if action === "restart"}
    <button
      class="button button--quiet corner player__act"
      type="button"
      aria-label={words.restart(words.names[selected])}
      title={words.restartWhy(words.names[selected])}
      onclick={() => onrestart?.(selected)}
    >
      {words.restartShort}
    </button>
  {/if}

  <div
    id="player-menu"
    class="player__menu corner"
    popover
    role="menu"
    tabindex="-1"
    aria-label={words.label}
    bind:this={menu}
    ontoggle={toggled}
    onkeydown={keyed}
  >
    {#each all as player (player)}
      <button
        class="player__item corner"
        type="button"
        role="menuitemradio"
        aria-checked={player === selected}
        onclick={() => pick(player)}
      >
        <ProviderMark {player} size={28} />
        <span class="player__text">
          <span class="player__name">{words.names[player]}</span>
          <span class="player__state">{stateOf(player)}</span>
        </span>
        {#if player === selected}<Icon name="check" size={18} />{/if}
      </button>
    {/each}
  </div>

</div>

<style>
  .player {
    position: relative;
    display: grid;
    justify-items: start;
  }

  .player__pick {
    --r: var(--r-control);
    display: flex;
    align-items: center;
    gap: var(--s3);
    /* The row's ground reaches past the column, so the player's mark and the chevron stand on
       the edges of whatever is stacked under the row. */
    width: calc(100% + var(--s2) + var(--s3));
    height: 56px;
    margin: 0 calc(-1 * var(--s3)) 0 calc(-1 * var(--s2));
    padding: 0 var(--s3) 0 var(--s2);
    border: 0;
    background: none;
    text-align: left;
    anchor-name: --player;
    transition:
      background-color var(--t-press) var(--ease),
      scale var(--t-state) var(--ease);
  }

  .player__pick:hover,
  .player__pick[aria-expanded="true"] {
    background: var(--wash);
  }

  .player__pick:active {
    background: var(--wash-strong);
    scale: 0.97;
    transition-duration: var(--t-press);
  }

  .player__text {
    flex: 1;
    min-width: 0;
    display: grid;
  }

  .player__name {
    font: var(--text-label);
  }

  .player__state {
    min-height: 16px;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  /* The menu opens under the row and takes its width. It is the one raised surface on the
     screen, so it gets a ground of its own and a shadow. */
  .player__menu {
    --r: var(--r-panel);
    position-anchor: --player;
    inset: auto;
    top: anchor(bottom);
    left: anchor(left);
    width: anchor-size(width);
    margin: var(--s1) 0 0;
    padding: var(--s1);
    border: 1px solid var(--rule-soft);
    /* Solid in every tone: the choices stand over "Create a Pod" (styles/tokens.css, --menu). */
    background: var(--menu);
    color: var(--fg);
    box-shadow: 0 14px 36px var(--shadow);
  }

  .player__item {
    transition: background-color var(--t-press) var(--ease), color var(--t-press) var(--ease);
    --r: var(--r-row);
    display: flex;
    align-items: center;
    gap: var(--s3);
    width: 100%;
    height: 48px;
    padding: 0 var(--s3) 0 var(--s2);
    border: 0;
    background: none;
    text-align: left;
  }

  .player__item:hover,
  .player__item:focus-visible {
    background: var(--wash);
  }

  .player__item:focus-visible {
    outline-offset: -2px;
  }

  /* On the row, before the chevron, in the middle of its height. */
  .player__act {
    position: absolute;
    top: 12px;
    right: calc(var(--s3) + 20px);
    height: 32px;
    color: var(--fg);
    font: var(--text-strong);
  }

  /* The words make room for it. */
  .player__text--short {
    padding-right: 84px;
  }

  @media (prefers-reduced-motion: reduce) {
    .player__pick {
      transition: none;
    }
  }
</style>
