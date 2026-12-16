<!-- <wtl> project: orca | file: apps/desktop/src/pod/People.svelte | author: watchthelight </wtl> -->
<!-- The people of the Pod in one row: who they are, which player each uses, who hosts.
     The host reaches what the guests may do from each guest's name. The way out of the Pod is at
     the end of the row. -->
<script lang="ts">
  import { CROWDED_FROM, others, pictureOf, podIsFull, type Participant, type PodView, type Refusal } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { pod as words } from "../strings/pod";
  import Avatar from "../ui/Avatar.svelte";
  import Icon from "../ui/Icon.svelte";
  import { onMount } from "svelte";
  import { friendsAsk, friendsList, friendsState, reason as why } from "../lib/shell";
  import { friends as friendWords } from "../strings/friends";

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

  /** The open guest menu, by seat. */
  let menus = $state<Record<number, HTMLElement | null>>({});
  let menuOpen = $state<number | null>(null);
  let asking = $state(false);
  /** The seat whose Remove from Pod was chosen once; the item now asks to be chosen again. */
  let removing = $state<number | null>(null);

  // Handing the Pod to a guest (2.5.5). The host offers from a guest's menu; the guest gets
  // the question where the end of the row is, with Accept and Decline; the host stays the
  // host until that guest's Orca has started to host on Accept.
  /** The guest the Pod is offered to, if any. */
  const offer = $derived(view.offer ?? null);
  const offered = $derived(offer === null ? null : (view.guests.find((guest) => guest.id === offer) ?? null));
  const offeredToMe = $derived(offer !== null && offer === view.you && view.role === "guest");
  const canOffer = $derived(view.can_offer ?? "no");
  /** Why Transfer host is off, in words, or null when it works. */
  const offerOff = $derived(
    canOffer === "needs_update"
      ? words.transferNeedsUpdate
      : canOffer === "unsupported"
        ? words.transferUnsupported
        : null,
  );
  /** Accept was pressed: this side is starting to host, and the buttons wait. */
  let accepting = $state(false);
  $effect(() => {
    if (!offeredToMe) accepting = false;
  });
  /** What the others read while an offer stands: the two it is between see their own lines. */
  const offerLine = $derived(
    offered !== null && !offeredToMe && view.role === "guest" && view.host !== null
      ? words.offerToOther(view.host.name, offered.name)
      : null,
  );

  async function answerOffer(accept: boolean): Promise<void> {
    accepting = accept;
    const refusal = await link.send({ do: "answer_offer", accept });
    if (refusal !== null) {
      accepting = false;
      onrefused(refusal);
    }
  }

  const hosting = $derived(view.role === "host");
  const crowded = $derived(1 + view.guests.length >= CROWDED_FROM);
  /** Name and line on pointing, where a crowded row shows only the picture. */
  const hint = (person: Participant): string | undefined =>
    crowded ? `${person.name}, ${line(person)}` : undefined;
  const theOthers = $derived(others(view));
  const otherNames = $derived(words.together(theOthers.map((person) => person.name)));
  /** The longest name the end question names in the row. */
  const ASK_NAME_CHARS = 16;

  /** This person's Orca id while friends are on, and the ids already friends or asked. */
  let myId = $state<string | null>(null);
  let known = $state<Set<string>>(new Set());
  let friendNotice = $state<string | null>(null);
  let friendTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => () => clearTimeout(friendTimer));

  onMount(() => {
    void (async () => {
      const mine = await friendsState().catch(() => null);
      if (mine?.on !== true || mine.id === null) return;
      myId = mine.id;
      const page = await friendsList().catch(() => null);
      if (page !== null) {
        known = new Set([...page.friends, ...page.outgoing].map((person) => person.id));
      }
    })();
  });

  function canBefriend(person: Participant): boolean {
    const id = person.orca_id;
    return myId !== null && id !== undefined && id !== myId && person.id !== view.you && !known.has(id);
  }

  async function befriend(person: Participant): Promise<void> {
    const id = person.orca_id;
    if (id === undefined) return;
    friendNotice = null;
    try {
      const asked = await friendsAsk({ id });
      known = new Set([...known, id]);
      // The button goes once the service has answered, so the words say what became of it:
      // a request went out, or the two are friends already.
      friendNotice =
        asked === "friends" ? friendWords.friendsWith(person.name) : friendWords.friendAsked(person.name);
      clearTimeout(friendTimer);
      friendTimer = setTimeout(() => (friendNotice = null), 6000);
    } catch (error) {
      friendNotice = friendWords.failed(why(error));
    }
  }

  /** Whose player plays an advertisement now, which the Pod waits for. */
  const adverts = $derived(view.adverts ?? []);
  const adWait = $derived.by(() => {
    if (adverts.length === 0) return null;
    const everyone = [view.host, ...view.guests].filter((p): p is Participant => p !== null);
    const names = everyone
      .filter((person) => adverts.includes(person.id) && person.id !== view.you)
      .map((person) => person.name);
    return words.adWait(names, adverts.includes(view.you));
  });

  function line(person: Participant): string {
    if (person.presence === "reconnecting") return words.reconnecting;
    if (person.presence === "gone") return words.disconnected;
    if (adverts.includes(person.id)) return words.inAd;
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
    if (hosting && theOthers.length > 0 && !asking) {
      asking = true;
      return;
    }
    asking = false;
    onleave();
  }

  function menuKeys(event: KeyboardEvent, menu: HTMLElement | null): void {
    const items = Array.from(menu?.querySelectorAll<HTMLElement>("button") ?? []);
    const at = items.indexOf(document.activeElement as HTMLElement);
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    items[(at + step + items.length) % items.length]?.focus();
  }
</script>

{#snippet who(person: Participant)}
  <!-- In a crowded row the picture stands alone: the name and line are kept for a screen reader
       and shown on pointing. -->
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

{#snippet addFriend(person: Participant)}
  {#if canBefriend(person)}
    <button
      class="icon-button corner people__befriend"
      type="button"
      aria-label="{friendWords.addFriend}: {person.name}"
      title="{friendWords.addFriend}: {person.name}"
      onclick={() => void befriend(person)}
    >
      <Icon name="people" size={18} />
    </button>
  {/if}
{/snippet}

<div class="people" class:people--crowded={crowded}>  <ul class="people__list">
    {#if view.host !== null}
      <li class="person" title={hint(view.host)}>{@render who(view.host)}{@render addFriend(view.host)}</li>
    {/if}
    {#each view.guests as guest (guest.id)}
      {#if hosting}
        <li>
          <button
            class="person person--menu corner"
            type="button"
            style:anchor-name="--guest-{guest.id}"
            popovertarget="guest-menu-{guest.id}"
            aria-haspopup="menu"
            aria-expanded={menuOpen === guest.id}
            aria-label={words.guestMenuOf(guest.name)}
            title={hint(guest) ?? words.guestMenu}
          >
            {@render who(guest)}
            <Icon name="chevron-down" size={16} />
          </button>
          <div
            id="guest-menu-{guest.id}"
            class="people__menu surface corner"
            style:position-anchor="--guest-{guest.id}"
            popover
            role="menu"
            tabindex="-1"
            aria-label={words.guestMenu}
            bind:this={menus[guest.id]}
            ontoggle={(event) => {
              const open = event.newState === "open";
              menuOpen = open ? guest.id : menuOpen === guest.id ? null : menuOpen;
              if (open) menus[guest.id]?.querySelector("button")?.focus();
              else if (removing === guest.id) removing = null;
            }}
            onkeydown={(event) => menuKeys(event, menus[guest.id] ?? null)}
          >
            <!-- What guests may do holds for every guest in the Pod, so it is said once for all. -->
            <p class="people__group" id="guest-menu-{guest.id}-all">{words.allGuests}</p>
            <div role="group" aria-labelledby="guest-menu-{guest.id}-all">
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
            </div>
            <hr class="people__rule" />
            {#if canBefriend(guest)}
              <button
                class="people__item corner"
                type="button"
                role="menuitem"
                onclick={() => {
                  menus[guest.id]?.hidePopover();
                  void befriend(guest);
                }}
              >
                <span class="people__check"></span>
                {friendWords.addFriend}
              </button>
            {/if}
            <!-- The guest is asked first: nothing starts on their computer before they accept.
                 Off with its reason when somebody would be left behind. -->
            {#if offer === guest.id}
              <button
                class="people__item corner"
                type="button"
                role="menuitem"
                onclick={() => {
                  menus[guest.id]?.hidePopover();
                  void ask({ do: "offer_host", to: null });
                }}
              >
                <span class="people__check"></span>
                {words.transferTakeBack}
              </button>
            {:else}
              <button
                class="people__item corner"
                type="button"
                role="menuitem"
                aria-disabled={offerOff !== null || canOffer !== "yes"}
                title={offerOff ?? undefined}
                onclick={() => {
                  if (canOffer !== "yes") return;
                  menus[guest.id]?.hidePopover();
                  void ask({ do: "offer_host", to: guest.id });
                }}
              >
                <span class="people__check"></span>
                <span class="people__label">
                  {words.transferHostTo(guest.name)}
                  {#if offerOff !== null}<span class="people__why">{offerOff}</span>{/if}
                </span>
              </button>
            {/if}
            <button
              class="people__item corner"
              type="button"
              role="menuitem"
              onclick={() => {
                // Taking somebody out of the Pod is asked about once, as clearing the queue is.
                if (removing !== guest.id) {
                  removing = guest.id;
                  return;
                }
                removing = null;
                menus[guest.id]?.hidePopover();
                void ask({ do: "remove_guest", who: guest.id });
              }}
            >
              <span class="people__check"></span>
              {removing === guest.id ? words.removeGuestSure(guest.name) : words.removeNamed(guest.name)}
            </button>
          </div>
        </li>
      {:else}
        <li class="person" title={hint(guest)}>{@render who(guest)}{@render addFriend(guest)}</li>
      {/if}
    {/each}
    {#if hosting && oninvite !== undefined && !podIsFull(view.guests)}
      <li>
        <button class="person person--menu corner" type="button" title={words.invite} onclick={oninvite}>
          <Avatar />
          <span class="person__text">
            <span class="person__line">
              {view.guests.length === 0 ? words.inviteFirst : words.inviteAnother}
            </span>
          </span>
        </button>
      </li>
    {/if}
  </ul>

  <div class="people__end">
    <p
      class="note people__notice"
      class:people__notice--empty={notice === null &&
        friendNotice === null &&
        offerLine === null &&
        adWait === null}
      role="status"
    >
      {notice ?? friendNotice ?? offerLine ?? adWait ?? ""}
    </p>
    {#if view.player.provider === "simulated"}
      <p class="note" title={words.simulated}>{words.services.simulated}</p>
    {/if}
    {#if offeredToMe && view.host !== null}
      <!-- The host's offer of the Pod: the question stands where the way out of the Pod is,
           as the question before ending a Pod does. -->
      <span class="people__ask people__offer" role="status" title={words.offerToYou(view.host.name)}>
        {accepting ? words.offerStarting : words.offerToYou(view.host.name)}
      </span>
      <button
        class="button button--solid corner people__word people__offer"
        type="button"
        disabled={accepting || view.can_host === false}
        title={view.can_host === false ? words.offerCantHost : words.offerAcceptHint}
        onclick={() => void answerOffer(true)}
      >
        {words.offerAccept}
      </button>
      <button
        class="button button--quiet corner people__word people__offer"
        type="button"
        disabled={accepting}
        onclick={() => void answerOffer(false)}
      >
        {words.offerDecline}
      </button>
    {:else if hosting && offered !== null}
      <span class="people__ask people__offer" role="status" title={words.offerWaiting(offered.name)}>
        {words.offerWaiting(offered.name)}
      </span>
      <button
        class="button button--quiet corner people__word people__offer"
        type="button"
        onclick={() => void ask({ do: "offer_host", to: null })}
      >
        {words.offerTakeBack}
      </button>
    {:else if asking && theOthers.length > 0}
      <!-- Names only when they fit: with two guests or a long name the question asks about everyone. -->
      <span class="people__ask" title={words.endQuestion(otherNames)}>
        {theOthers.length === 1 && otherNames.length <= ASK_NAME_CHARS
          ? words.endQuestion(otherNames)
          : words.endQuestionAll}
      </span>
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
    /* Never wider than the window: the names give way. */
    min-width: 0;
    max-width: 100%;
  }

  .people__list {
    display: flex;
    align-items: center;
    gap: var(--s6);
    min-width: 0;
    flex: 1 1 auto;
    overflow: hidden;
  }

  /* Names give way first: the end of the row keeps its buttons whole. */
  /* More than three people: pictures only, closer together. The words stay for a screen
     reader (lib/pod.ts, CROWDED_FROM). */
  .people--crowded .people__list {
    gap: var(--s3);
  }

  .people--crowded .person__text {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .people__list > li {
    min-width: 0;
    flex-shrink: 1;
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
    transition: background-color var(--t-press) var(--ease);
  }

  .person--menu:hover,
  .person--menu[aria-expanded="true"] {
    background: var(--wash);
  }

  .person--menu :global(.icon) {
    color: var(--fg-soft);
  }

  .people__befriend {
    flex: none;
  }

  .person__text {
    min-width: 0;
    display: flex;
    flex-direction: column;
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
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* A person never reaches into the next one: the text ends in an ellipsis, the picture stays. */
  .person {
    max-width: 100%;
  }

  /* The button reaches past its place by its negative margins, on both sides. Without them in
     the sum it was held 16 pixels short and cut every guest's line with room to spare. */
  .people__list > li > .person--menu {
    max-width: calc(100% + 2 * var(--s2));
  }

  .person :global(.avatar),
  .person--menu :global(.icon) {
    flex-shrink: 0;
  }

  .people__menu {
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

  .people__group {
    margin: var(--s1) var(--s2) 0;
    font: var(--text-meta);
    color: var(--fg-soft);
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
    flex-shrink: 0;
    max-width: 70%;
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
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .people__word {
    font: var(--text-body);
    flex-shrink: 0;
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
     it stands. The offer of the Pod comes the same way. */
  .people__list > li,
  .people__offer {
    transition: opacity var(--t-enter) var(--ease-enter);
  }

  @starting-style {
    .people__list > li,
    .people__offer {
      opacity: 0;
    }
  }

  /* A menu item with its reason under it, when it is off. */
  .people__label {
    display: grid;
    gap: 2px;
    text-align: start;
  }

  .people__why {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .people__item[aria-disabled="true"] {
    color: var(--fg-soft);
    cursor: default;
  }

  @media (prefers-reduced-motion: reduce) {
    .people__list > li,
    .people__offer {
      transition: none;
    }
  }
</style>
