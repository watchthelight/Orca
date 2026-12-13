<!-- <wtl> project: orca | file: apps/desktop/src/pod/People.svelte | author: watchthelight </wtl> -->
<!-- The two people of the Pod in one row: who they are, which player each uses, who hosts.
     The host reaches what the guest may do from the guest's name. The way out of the Pod is at
     the end of the row. -->
<script lang="ts">
  import { friend, pictureOf, type Participant, type PodView, type Refusal } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { pod as words } from "../strings/pod";
  import Avatar from "../ui/Avatar.svelte";
  import Icon from "../ui/Icon.svelte";

  let {
    view,
    notice,
    link,
    oninvite,
    onleave,
    onrefused,
  }: {
    view: PodView;
    /** The last thing that did not work, in words, or null. */
    notice: string | null;
    link: PodLink;
    /** Opens the invitation. Only the host has one to show. */
    oninvite?: (() => void) | undefined;
    /** Leaves the Pod, or ends it. */
    onleave: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  let menu = $state<HTMLElement | null>(null);
  let menuOpen = $state(false);
  let asking = $state(false);
  /** Remove from Pod was chosen once; the item now asks to be chosen again. */
  let removing = $state(false);

  const hosting = $derived(view.role === "host");
  const other = $derived(friend(view));

  function line(person: Participant): string {
    if (person.presence === "reconnecting") return words.reconnecting;
    if (person.presence === "gone") return words.disconnected;
    return words.roleLine(words.services[person.provider], person.id === 0 ? "host" : "guest");
  }

  async function ask(command: Parameters<PodLink["send"]>[0]): Promise<void> {
    const refusal = await link.send(command);
    if (refusal !== null) onrefused(refusal);
  }

  function allow(what: "queue" | "playback"): void {
    void ask({
      do: "permissions",
      permissions: { ...view.permissions, [what]: !view.permissions[what] },
    });
  }

  function leave(): void {
    // Ending a Pod somebody else is in is asked about once.
    if (hosting && other !== null && !asking) {
      asking = true;
      return;
    }
    asking = false;
    onleave();
  }

  function menuKeys(event: KeyboardEvent): void {
    const items = Array.from(menu?.querySelectorAll<HTMLElement>("button") ?? []);
    const at = items.indexOf(document.activeElement as HTMLElement);
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    items[(at + step + items.length) % items.length]?.focus();
  }
</script>

{#snippet who(person: Participant)}
  <Avatar
    name={person.name}
    hue={person.avatar.hue}
    picture={pictureOf(view, person.id)}
    away={person.presence !== "here"}
  />
  <span class="person__text">
    <span class="person__name">{person.name}</span>
    <span class="person__line">{line(person)}</span>
  </span>
{/snippet}

<div class="people">
  <ul class="people__list">
    {#if view.host !== null}
      <li class="person">{@render who(view.host)}</li>
    {/if}
    {#if view.guest !== null}
      {#if hosting}
        <li>
          <button
            class="person person--menu corner"
            type="button"
            popovertarget="guest-menu"
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            title={words.guestMenu(view.guest.name)}
          >
            {@render who(view.guest)}
            <Icon name="chevron-down" size={16} />
          </button>
          <div
            id="guest-menu"
            class="people__menu surface corner"
            popover
            role="menu"
            tabindex="-1"
            aria-label={words.guestMenu(view.guest.name)}
            bind:this={menu}
            ontoggle={(event) => {
              menuOpen = event.newState === "open";
              if (menuOpen) menu?.querySelector("button")?.focus();
              else removing = false;
            }}
            onkeydown={menuKeys}
          >
            <button
              class="people__item corner"
              type="button"
              role="menuitemcheckbox"
              aria-checked={view.permissions.queue}
              onclick={() => allow("queue")}
            >
              <span class="people__check">
                {#if view.permissions.queue}<Icon name="check" size={18} />{/if}
              </span>
              {words.mayQueue}
            </button>
            <button
              class="people__item corner"
              type="button"
              role="menuitemcheckbox"
              aria-checked={view.permissions.playback}
              onclick={() => allow("playback")}
            >
              <span class="people__check">
                {#if view.permissions.playback}<Icon name="check" size={18} />{/if}
              </span>
              {words.mayPlay}
            </button>
            <hr class="people__rule" />
            <button
              class="people__item corner"
              type="button"
              role="menuitem"
              onclick={() => {
                // Taking somebody out of the Pod is asked about once, as clearing the queue is.
                if (!removing) {
                  removing = true;
                  return;
                }
                removing = false;
                menu?.hidePopover();
                void ask({ do: "remove_guest" });
              }}
            >
              <span class="people__check"></span>
              {removing ? words.removeGuestSure(view.guest.name) : words.removeGuest}
            </button>
          </div>
        </li>
      {:else}
        <li class="person">{@render who(view.guest)}</li>
      {/if}
    {:else if hosting && oninvite !== undefined}
      <li>
        <button class="person person--menu corner" type="button" title={words.invite} onclick={oninvite}>
          <Avatar />
          <span class="person__text">
            <span class="person__line">{words.waitingForFriend}</span>
          </span>
        </button>
      </li>
    {/if}
  </ul>

  <div class="people__end">
    <p class="note people__notice" class:people__notice--empty={notice === null} role="status">
      {notice ?? ""}
    </p>
    {#if view.player.provider === "simulated"}
      <p class="note" title={words.simulated}>{words.services.simulated}</p>
    {/if}
    {#if asking && other !== null}
      <span class="people__ask">{words.endQuestion(other.name)}</span>
      <button class="button button--line corner people__word" type="button" onclick={leave}>
        {words.endPod}
      </button>
      <button
        class="button button--quiet corner people__word"
        type="button"
        onclick={() => (asking = false)}
      >
        {words.cancel}
      </button>
    {:else}
      <button class="button button--quiet corner people__word" type="button" onclick={leave}>
        {hosting ? words.endPod : words.leavePod}
      </button>
    {/if}
  </div>
</div>

<style>
  .people {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s4);
    height: 56px;
    padding: 0 var(--s4) 0 var(--s6);
  }

  .people__list {
    display: flex;
    align-items: center;
    gap: var(--s6);
    min-width: 0;
  }

  .person {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  /* A person the host can act on looks like the others until it is pointed at. */
  .person--menu {
    --r: var(--r-control);
    height: 44px;
    margin: 0 calc(-1 * var(--s2));
    padding: 0 var(--s2);
    border: 0;
    background: none;
    text-align: left;
    anchor-name: --guest;
    transition: background-color var(--t-press) var(--ease);
  }

  .person--menu:hover,
  .person--menu[aria-expanded="true"] {
    background: var(--wash);
  }

  .person--menu :global(.icon) {
    color: var(--fg-soft);
  }

  .person__text {
    min-width: 0;
    display: grid;
  }

  .person__name {
    font: var(--text-strong);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 180px;
  }

  .person__line {
    font: var(--text-meta);
    color: var(--fg-soft);
    white-space: nowrap;
  }

  .people__menu {
    position-anchor: --guest;
    inset: auto;
    top: anchor(bottom);
    left: anchor(left);
    min-width: 240px;
    margin: var(--s1) 0 0;
    padding: var(--s1);
  }

  .people__item {
    transition: background-color var(--t-press) var(--ease), color var(--t-press) var(--ease);
    --r: var(--r-row);
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 100%;
    height: 36px;
    padding: 0 var(--s3) 0 var(--s2);
    border: 0;
    background: none;
    text-align: left;
    white-space: nowrap;
  }

  .people__item:hover,
  .people__item:focus-visible {
    background: var(--wash);
  }

  .people__item:focus-visible {
    outline-offset: -2px;
  }

  .people__check {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
  }

  .people__rule {
    height: 1px;
    margin: var(--s1) var(--s2);
    border: 0;
    background: var(--rule-soft);
  }

  .people__end {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-width: 0;
  }

  .people__notice {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--fg);
    user-select: text;
    -webkit-user-select: text;
  }

  .people__ask {
    font: var(--text-body);
    white-space: nowrap;
  }

  .people__word {
    font: var(--text-body);
  }

  @media (prefers-reduced-motion: reduce) {
    .person--menu {
      transition: none;
    }
  }
  /* Kept in the page while empty, so a screen reader announces the words when they come. */
  .people__notice--empty {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
  }

  /* Somebody arriving, or the empty seat coming back after they left: the seat fades in where
     it stands. */
  .people__list > li {
    transition: opacity var(--t-enter) var(--ease-enter);
  }

  @starting-style {
    .people__list > li {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .people__list > li {
      transition: none;
    }
  }
</style>
