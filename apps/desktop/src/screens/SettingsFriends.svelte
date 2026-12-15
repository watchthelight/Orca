<!-- <wtl> project: orca | file: apps/desktop/src/screens/SettingsFriends.svelte | author: watchthelight </wtl> -->
<!-- Settings > Friends (2.1): this month's Pod time and the friend of the month, then the
     friend code, adding someone by theirs, the requests both ways, and each friend with their
     streak and last Pod together; a friend opens their own page. The Friends screen from Home
     is a separate, simpler screen (Friends.svelte). Earlier text: friend code, adding someone by theirs, the requests both ways, and
     each friend with whether they are online, a Pod they host and the time spent together. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { copyText, selectText, type Copied } from "../lib/copy";
  import {
    cancelOf,
    changeThenRead,
    cleanCode,
    dayOf,
    type Asked,
    type Friend,
    type FriendsSummary,
    type FriendCode,
    type FriendsDesk,
    type FriendsPage,
    type FriendsState,
    type Person,
  } from "../lib/friends";
  import {
    friendsAnswer,
    friendsAsk,
    friendsCode,
    friendsList,
    friendsRemove,
    friendsState,
    friendsStats,
    friendsSummary,
    reason as why,
  } from "../lib/shell";
  import { friends as baseWords } from "../strings/friends";
  import FriendFace from "../ui/FriendFace.svelte";
  import FriendPage from "../ui/FriendPage.svelte";
  import { label as quickBlur } from "../lib/enter";
  import Icon from "../ui/Icon.svelte";
  import Question from "../ui/Question.svelte";
  import { tick } from "svelte";
  import { ab } from "../lib/preview";
  import { friendsWords } from "../strings/settings-ab";

  let {
    onjoinhost,
    desk = {
      state: friendsState,
      list: friendsList,
      code: friendsCode,
      ask: friendsAsk,
      answer: friendsAnswer,
      remove: friendsRemove,
      stats: friendsStats,
      summary: friendsSummary,
    },
  }: {

    /** Where the friends come from: the shell, unless the design laboratory hands in its own. */
    desk?: FriendsDesk | undefined;
    /** Asks to join the Pod a friend hosts. */
    onjoinhost: (id: string) => void;
  } = $props();

  /** PREVIEW (lib/preview.ts): pair 1 orders the tab, pair 2 words it. */
  const order = ab(1);
  const words = friendsWords(ab(2), baseWords);

  let standing = $state<FriendsState | null>(null);
  /** The list could not be read: said where the list would be, with Retry (pairs 1a and 1b). */
  let unread = $state<string | null>(null);
  let page = $state<FriendsPage | null>(null);
  let code = $state<FriendCode | null>(null);
  let typed = $state("");
  let notice = $state<string | null>(null);
  let busy = $state(false);
  /** A change went through, but the list could not be read again after it. */
  let stale = $state(false);
  let copied = $state<Copied>("idle");
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;
  let codeText = $state<HTMLElement | null>(null);
  let removing = $state<{ id: string; name: string } | null>(null);
  /** The friend whose page is open, or null for the list. */
  let opened = $state<Friend | null>(null);
  let summary = $state<FriendsSummary | null>(null);

  async function load(): Promise<void> {
    notice = null;
    standing = await desk.state().catch(() => null);
    if (standing?.on !== true) return;
    unread = null;
    try {
      page = await desk.list();
      stale = false;
    } catch (error) {
      if (order === "current") notice = words.failed(why(error));
      else unread = words.failed(why(error));
    }
    summary = desk.summary === undefined ? null : await desk.summary().catch(() => null);
  }

  /** The streak a row shows: the service's while both share stats, else this computer's. */
  function streakOf(friend: Friend): number {
    return Math.max(friend.streak ?? 0, friend.local_streak ?? 0);
  }

  /** When the two were last in a Pod together, by the service or this computer. */
  function lastOf(friend: Friend): number | null {
    const kept = friend.last_together_ms ?? null;
    const here = friend.together !== null && friend.together.last_ms > 0 ? friend.together.last_ms : null;
    if (kept === null) return here;
    return here === null ? kept : Math.max(kept, here);
  }

  /**
   * Makes a change and reads the list again. Resolves to whether the change went through,
   * which is what callers go by, never the words of the notice. A change that went through
   * keeps its words when only the read after it failed, and the list is then offered again.
   */
  async function act(
    work: () => Promise<unknown>,
    done: string | null | (() => string) = null,
  ): Promise<boolean> {
    busy = true;
    notice = null;
    const outcome = await changeThenRead(work, desk.list);
    if (outcome.done) {
      // Words that depend on what the change came to are made once it has come to it.
      notice = typeof done === "function" ? done() : done;
      stale = outcome.stale;
      if (outcome.page !== null) page = outcome.page;
    } else {
      notice = words.failed(why(outcome.failure));
    }
    busy = false;
    return outcome.done;
  }

  /**
   * Takes back a request. The list on show may be older than their answer, and taking back a
   * request that was accepted would end the friendship. So the list is read first, and the
   * request is taken back only when it is still out.
   */
  async function cancelRequest(person: Person): Promise<void> {
    busy = true;
    notice = null;
    let now: FriendsPage;
    try {
      now = await desk.list();
    } catch (error) {
      notice = words.failed(why(error));
      busy = false;
      return;
    }
    page = now;
    stale = false;
    const what = cancelOf(now, person.id);
    if (what === "cancel") {
      await act(() => desk.remove(person.id));
      return;
    }
    notice = what === "friends" ? words.acceptedMeanwhile(person.name) : words.requestGone;
    busy = false;
  }

  async function makeCode(): Promise<void> {
    busy = true;
    notice = null;
    copied = "idle";
    try {
      code = await desk.code();
    } catch (error) {
      notice = words.failed(why(error));
    }
    busy = false;
  }

  /** Copies the code and says what happened. A copy Windows refused leaves the code selected. */
  async function copyCode(): Promise<void> {
    if (code === null) return;
    clearTimeout(copiedTimer);
    copied = (await copyText(code.code)) ? "copied" : "failed";
    if (copied === "failed") selectText(codeText);
    else copiedTimer = setTimeout(() => (copied = "idle"), 2400);
  }

  $effect(() => () => clearTimeout(copiedTimer));

  /** Reads the list again: for Refresh where Settings puts it (pairs 1a and 1b). */
  export function reload(): void {
    void load();
  }

  /** Where the list stood when a friend was opened, so Back returns to that row (1a, 1b). */
  let returnTo: { id: string; top: number } | null = null;
  let rootNode = $state<HTMLElement | null>(null);
  const paneOf = (): HTMLElement | null => rootNode?.closest<HTMLElement>(".settings__pane") ?? null;

  async function openFriend(friend: Friend): Promise<void> {
    if (order === "current") {
      opened = friend;
      return;
    }
    returnTo = { id: friend.id, top: paneOf()?.scrollTop ?? 0 };
    opened = friend;
    await tick();
    paneOf()?.scrollTo(0, 0);
    rootNode?.querySelector<HTMLElement>(".page__head button")?.focus();
  }

  async function closeFriend(): Promise<void> {
    opened = null;
    if (order === "current" || returnTo === null) return;
    const back = returnTo;
    returnTo = null;
    await tick();
    paneOf()?.scrollTo(0, back.top);
    rootNode?.querySelector<HTMLElement>(`[data-friend="${back.id}"]`)?.focus();
  }

  onMount(() => {
    void load();
  });
</script>

<div class="friends friends--embedded" bind:this={rootNode}>
  <div class="friends__column">
    {#if order === "current" && standing?.on === true && opened === null}
      <button class="button button--quiet corner friends__refresh" type="button" disabled={busy} onclick={() => void load()}>
        {words.refresh}
      </button>
    {/if}

    {#snippet month()}
      {#if summary !== null}
        <section class="friends__group friends__month" aria-labelledby="friends-month">
          <h2 id="friends-month" class="friends__label">
            {words.monthTitle}{#if summary.local}<span class="friends__tag">{words.thisComputer}</span>{/if}
          </h2>
          <p class="friends__big">{words.monthTime(summary.pod_ms)}</p>
          <p class="friends__line">
            {summary.most === null ? words.monthNobody : words.monthMost(summary.most.name, summary.most.ms)}
          </p>
        </section>
      {/if}
    {/snippet}

    {#snippet codeRow()}
      <div class="friends__row">
        {#if code !== null}
          <span class="friends__code" aria-live="polite" bind:this={codeText}>{code.code}</span>
          <button class="button button--line corner friends__copy" type="button" onclick={() => void copyCode()}>
            {copied === "copied" ? words.codeCopied : words.copyCode}
          </button>
        {/if}
        <button class="button button--line corner" type="button" disabled={busy} onclick={() => void makeCode()}>
          {code === null ? words.newCode : words.anotherCode}
        </button>
      </div>
      <p class="friends__notice" class:friends__notice--none={copied !== "failed"} role="status">
        {copied === "failed" ? words.codeNotCopied : copied === "copied" ? words.codeCopied : ""}
      </p>
    {/snippet}

    {#snippet yourCode()}
      <section class="friends__group" aria-labelledby="friends-code">
        <h2 id="friends-code" class="friends__label">{words.yourCode}</h2>
        {#if words.codeLine !== ""}<p class="friends__line">{words.codeLine}</p>{/if}
        {@render codeRow()}
      </section>
    {/snippet}

    {#snippet addField()}
      <div class="friends__row">
        <input
          class="field corner friends__field"
          type="text"
          spellcheck="false"
          autocomplete="off"
          autocapitalize="characters"
          maxlength="12"
          aria-label={words.addField}
          placeholder={words.addField}
          bind:value={typed}
        />
        <button class="button button--solid corner" type="submit" disabled={busy || cleanCode(typed).length !== 8}>
          {words.add}
        </button>
      </div>
    {/snippet}

    {#snippet addForm(withCode: boolean)}
      <form
        class="friends__group"
        aria-labelledby="friends-add"
        onsubmit={(event) => {
          event.preventDefault();
          const wanted = cleanCode(typed);
          if (wanted.length === 8 && !busy) {
            // The service says whether a request went out or the two are friends, and the
            // line says that, not "sent" for both.
            let asked: Asked = "sent";
            void act(
              async () => void (asked = await desk.ask({ code: wanted })),
              () => (asked === "friends" ? words.nowFriends : words.requestSent),
            ).then((sent) => {
              if (sent) typed = "";
            });
          }
        }}
      >
        <h2 id="friends-add" class="friends__label">{words.addTitle}</h2>
        {@render addField()}
        {#if withCode}
          <!-- 1b: your own code in the same group, one line under the field. -->
          <div class="friends__own">
            <span class="friends__line">{words.yourCode}{words.codeLine !== "" ? `. ${words.codeLine}` : ""}</span>
          </div>
          {@render codeRow()}
        {/if}
      </form>
    {/snippet}

    {#snippet notices()}
      {#if notice !== null}
        <p class="friends__notice" role="status">{notice}</p>
      {/if}
      {#if stale}
        <p class="friends__notice friends__stale" role="status">
          {words.listStale}
          <button class="button button--line corner" type="button" disabled={busy} onclick={() => void load()}>
            {words.refresh}
          </button>
        </p>
      {/if}
      {#if unread !== null}
        <div class="friends__stale">
          <p class="friends__notice" role="alert">{unread}</p>
          <button class="button button--line corner" type="button" disabled={busy} onclick={() => void load()}>
            {words.retry}
          </button>
        </div>
      {/if}
    {/snippet}

    {#snippet requests()}
      {#if page !== null && page.incoming.length > 0}
        <section class="friends__group" aria-labelledby="friends-in">
          <h2 id="friends-in" class="friends__label">{words.incoming}</h2>
          <ul class="friends__list">
            {#each page.incoming as person (person.id)}
              <li class="friends__person">
                <FriendFace {person} />
                <span class="friends__name">{person.name}</span>
                <button class="button button--solid corner" type="button" aria-label="{words.accept}: {person.name}" disabled={busy} onclick={() => void act(() => desk.answer(person.id, true))}>
                  {words.accept}
                </button>
                <button class="button button--line corner" type="button" aria-label="{words.decline}: {person.name}" disabled={busy} onclick={() => void act(() => desk.answer(person.id, false))}>
                  {words.decline}
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {/if}
    {/snippet}

    {#snippet people(heading: boolean)}
      {#if page !== null}
        <section class="friends__group" aria-labelledby="friends-all">
          <h2 id="friends-all" class="friends__label" class:friends__unseen={!heading}>{words.title}</h2>
          {#if page.friends.length === 0}
            <p class="friends__line">{words.none}</p>
          {:else}
            <ul class="friends__list">
              {#each page.friends as friend (friend.id)}
                {@const last = lastOf(friend)}
                {@const streak = streakOf(friend)}
                <li class="friends__person">
                  <FriendFace person={friend} />
                  <button
                    class="friends__text friends__open"
                    type="button"
                    data-friend={friend.id}
                    aria-label={words.openFriend(friend.name)}
                    disabled={desk.stats === undefined}
                    onclick={() => void openFriend(friend)}
                  >
                    <span class="friends__name">
                      {friend.name}
                      <span class="friends__more" aria-hidden="true"><Icon name="chevron-right" size={16} /></span>
                    </span>
                    <span class="friends__sub">
                      <span class="friends__dot" class:friends__dot--on={friend.online} aria-hidden="true"></span>
                      {friend.online ? words.online : words.offline}
                    </span>
                    {#if friend.hosting !== null}
                      <span class="friends__sub">{words.hosting(friend.hosting.provider, friend.hosting.people, friend.hosting.seats)}</span>
                    {/if}
                    <span class="friends__sub">
                      {friend.together === null ? words.neverTogether : words.together(friend.together.listened_ms, friend.together.pods)}
                    </span>
                    {#if last !== null}
                      <span class="friends__sub">{words.lastTogether(dayOf(last))}</span>
                    {/if}
                    {#if streak >= 2}
                      <span class="friends__sub">{words.streak(streak)}</span>
                    {/if}
                  </button>
                  {#if friend.hosting !== null && friend.hosting.people < friend.hosting.seats}
                    <button class="button button--solid corner" type="button" aria-label="{words.join}: {friend.name}" onclick={() => onjoinhost(friend.id)}>
                      {words.join}
                    </button>
                  {/if}
                  <button class="button button--quiet corner" type="button" aria-label="{words.remove}: {friend.name}" disabled={busy} onclick={() => (removing = { id: friend.id, name: friend.name })}>
                    {words.remove}
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </section>
      {/if}
    {/snippet}

    {#snippet outgoing()}
      {#if page !== null && page.outgoing.length > 0}
        <section class="friends__group" aria-labelledby="friends-out">
          <h2 id="friends-out" class="friends__label">{words.outgoing}</h2>
          <ul class="friends__list">
            {#each page.outgoing as person (person.id)}
              <li class="friends__person">
                <FriendFace {person} />
                <span class="friends__name">{person.name}</span>
                <button class="button button--line corner" type="button" aria-label="{words.cancelRequest}: {person.name}" disabled={busy} onclick={() => void cancelRequest(person)}>
                  {words.cancelRequest}
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {/if}
    {/snippet}

    <!-- The list and a friend's page give way to each other in place, with the quick blur of
         the other Settings pages (lib/enter.ts, label). -->
    <div class="friends__views">
    {#key opened?.id ?? "list"}
    <div class="friends__view" transition:quickBlur>
    {#if opened !== null && desk.stats !== undefined}
      {@const friend = opened}
      <FriendPage
        {friend}
        load={desk.stats}
        {busy}
        onback={() => void closeFriend()}
        onremove={() => (removing = { id: friend.id, name: friend.name })}
      />
    {:else if standing !== null && !standing.on}
      <p class="friends__line">{words.offLine}</p>
    {:else if standing !== null}
      {@const empty = page !== null && page.friends.length === 0 && page.incoming.length === 0}
      {#if order === "current"}
        {@render month()}
        {@render yourCode()}
        {@render addForm(false)}
        {@render notices()}
        {@render requests()}
        {@render people(true)}
        {@render outgoing()}
      {:else if order === "a"}
        <!-- 1a: the people first; adding someone and your own code after them, unless there
             is nobody yet, when they come first. The month last. -->
        {@render notices()}
        {#if empty || page === null}
          {@render addForm(false)}
          {@render yourCode()}
          {@render people(true)}
        {:else}
          {@render requests()}
          {@render people(true)}
          {@render outgoing()}
          {@render addForm(false)}
          {@render yourCode()}
        {/if}
        {@render month()}
      {:else}
        <!-- 1b: requests, then one group to add someone with your own code under it, then
             the people. The month last. -->
        {@render notices()}
        {@render requests()}
        {@render addForm(true)}
        {@render people(true)}
        {@render outgoing()}
        {@render month()}
      {/if}
    {/if}
    </div>
    {/key}
    </div>

    {#if removing !== null}
      {@const gone = removing}
      <Question
        title={words.removeTitle(gone.name)}
        line={words.removeLine}
        confirm={words.removeYes}
        cancel={words.removeNo}
        onconfirm={() => {
          removing = null;
          opened = null;
          void act(() => desk.remove(gone.id));
        }}
        oncancel={() => (removing = null)}
      />
    {/if}
  </div>
</div>

<style>
  .friends__views {
    display: grid;
  }

  .friends__view {
    grid-area: 1 / 1;
    display: flex;
    flex-direction: column;
    gap: var(--s5);
    min-width: 0;
  }

  /* A friend's row opens their page (2.1): the arrow by the name says so, and the row lights
     up under the pointer like other things that open. */
  .friends__open {
    display: grid;
    min-width: 0;
    margin: calc(-1 * var(--s1)) calc(-1 * var(--s2));
    padding: var(--s1) var(--s2);
    border: 0;
    border-radius: var(--r-control);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: background var(--t-state) var(--ease-ambient);
  }

  .friends__open:hover:not(:disabled) {
    background: var(--rule-soft);
  }

  .friends__open:active:not(:disabled) {
    transform: scale(0.99);
  }

  .friends__more {
    display: inline-flex;
    vertical-align: middle;
    color: var(--fg-soft);
  }

  .friends__open:hover:not(:disabled) .friends__more {
    color: var(--fg);
  }

  @media (prefers-reduced-motion: reduce) {
    .friends__open {
      transition: none;
    }

    .friends__open:active:not(:disabled) {
      transform: none;
    }
  }

  .friends__open:disabled {
    cursor: default;
  }

  .friends__open:focus-visible {
    outline: 2px solid var(--fg);
    outline-offset: 2px;
  }

  .friends__tag {
    margin-left: var(--s2);
    color: var(--fg-soft);
    font: var(--text-meta);
  }

  .friends__big {
    margin: 0;
    font: var(--text-strong);
  }

  /* Inside Settings the page scrolls, not this list. */
  .friends.friends--embedded {
    height: auto;
    overflow: visible;
  }

  .friends.friends--embedded .friends__column {
    padding: 0;
    max-width: none;
  }

  /* A group's label stands under the screen's title in weight and size, as in Settings. */
  .friends__label {
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg-soft);
  }

  .friends {
    height: 100%;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--rule) transparent;
  }

  .friends__column {
    padding: var(--s6) var(--s6) calc(var(--bar-height) + var(--s6));
    display: flex;
    flex-direction: column;
    gap: var(--s5);
    max-width: 640px;
    margin: 0 auto;
  }
  .friends__refresh {
    margin-left: auto;
  }
  .friends__group {
    display: flex;
    flex-direction: column;
    gap: var(--s3);
  }
  .friends__row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s3);
  }
  .friends__field {
    flex: 1 1 12ch;
    min-width: 0;
  }
  .friends__code {
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.18em;
    font-weight: 500;
    user-select: text;
    -webkit-user-select: text;
  }
  .friends__line,
  .friends__notice {
    margin: 0;
    color: var(--fg-soft);
  }
  .friends__notice {
    color: var(--fg);
    user-select: text;
    -webkit-user-select: text;
  }
  /* Kept in the page while empty, so a screen reader hears the words when they come. */
  .friends__notice--none {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .friends__stale {
    display: flex;
    align-items: center;
    gap: var(--s3);
  }
  /* The word on the button changes; the button does not change its width with it. */
  .friends__copy {
    min-width: 88px;
  }
  .friends__own {
    margin-top: var(--s1);
  }
  .friends__unseen {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .friends__list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s3);
  }
  .friends__person {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-width: 0;
  }
  .friends__text {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-width: 0;
  }
  .friends__name {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }
  .friends__sub {
    display: flex;
    align-items: center;
    gap: var(--s2);
    color: var(--fg-soft);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .friends__dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--wash-strong);
    flex: none;
  }
  .friends__dot--on {
    background: var(--presence);
  }
</style>
