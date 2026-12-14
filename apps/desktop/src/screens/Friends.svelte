<!-- <wtl> project: orca | file: apps/desktop/src/screens/Friends.svelte | author: watchthelight </wtl> -->
<!-- Friends: this person's friend code, adding someone by theirs, the requests both ways, and
     each friend with whether they are online, a Pod they host and the time spent together. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { cleanCode, type FriendCode, type FriendsPage, type FriendsState } from "../lib/friends";
  import {
    friendsAnswer,
    friendsAsk,
    friendsCode,
    friendsList,
    friendsRemove,
    friendsState,
    reason as why,
  } from "../lib/shell";
  import { friends as words } from "../strings/friends";
  import FriendFace from "../ui/FriendFace.svelte";
  import Icon from "../ui/Icon.svelte";
  import Question from "../ui/Question.svelte";

  let {
    onback,
    onsettings,
    onjoinhost,
  }: {
    onback: () => void;
    onsettings: () => void;
    /** Asks to join the Pod a friend hosts. */
    onjoinhost: (id: string) => void;
  } = $props();

  let standing = $state<FriendsState | null>(null);
  let page = $state<FriendsPage | null>(null);
  let code = $state<FriendCode | null>(null);
  let typed = $state("");
  let notice = $state<string | null>(null);
  let busy = $state(false);
  let copied = $state(false);
  let removing = $state<{ id: string; name: string } | null>(null);

  async function load(): Promise<void> {
    notice = null;
    standing = await friendsState().catch(() => null);
    if (standing?.on !== true) return;
    try {
      page = await friendsList();
    } catch (error) {
      notice = words.failed(why(error));
    }
  }

  async function act(work: () => Promise<void>, done: string | null = null): Promise<void> {
    busy = true;
    notice = null;
    try {
      await work();
      notice = done;
      page = await friendsList();
    } catch (error) {
      notice = words.failed(why(error));
    }
    busy = false;
  }

  async function makeCode(): Promise<void> {
    busy = true;
    notice = null;
    copied = false;
    try {
      code = await friendsCode();
    } catch (error) {
      notice = words.failed(why(error));
    }
    busy = false;
  }

  async function copyCode(): Promise<void> {
    if (code === null) return;
    await navigator.clipboard.writeText(code.code).catch(() => {});
    copied = true;
  }

  onMount(() => {
    void load();
  });
</script>

<div class="friends">
  <!-- The column scrolls inside the whole width, so the back arrow left of the title is not cut off. -->
  <div class="friends__column">
    <header class="middle__head">
      <button class="icon-button corner" type="button" aria-label={words.back} title={words.back} onclick={onback}>
        <Icon name="arrow-left" />
      </button>
      <h1 class="middle__title">{words.title}</h1>
      {#if standing?.on === true}
        <button class="button button--quiet corner friends__refresh" type="button" disabled={busy} onclick={() => void load()}>
          {words.refresh}
        </button>
      {/if}
    </header>

    {#if standing !== null && !standing.on}
      <p class="friends__line">{words.offLine}</p>
      <button class="button button--solid corner" type="button" onclick={onsettings}>{words.toSettings}</button>
    {:else if standing !== null}
      <section class="friends__group" aria-labelledby="friends-code">
        <h2 id="friends-code" class="settings__label">{words.yourCode}</h2>
        <p class="friends__line">{words.codeLine}</p>
        <div class="friends__row">
          {#if code !== null}
            <span class="friends__code" aria-live="polite">{code.code}</span>
            <button class="button button--line corner" type="button" onclick={() => void copyCode()}>
              {copied ? words.codeCopied : words.copyCode}
            </button>
          {/if}
          <button class="button button--line corner" type="button" disabled={busy} onclick={() => void makeCode()}>
            {words.newCode}
          </button>
        </div>
      </section>

      <form
        class="friends__group"
        aria-labelledby="friends-add"
        onsubmit={(event) => {
          event.preventDefault();
          const wanted = cleanCode(typed);
          if (wanted.length === 8 && !busy) {
            void act(() => friendsAsk({ code: wanted }), words.asked).then(() => {
              if (notice === words.asked) typed = "";
            });
          }
        }}
      >
        <h2 id="friends-add" class="settings__label">{words.addTitle}</h2>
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
      </form>

      {#if notice !== null}
        <p class="friends__notice" role="status">{notice}</p>
      {/if}

      {#if page !== null}
        {#if page.incoming.length > 0}
          <section class="friends__group" aria-labelledby="friends-in">
            <h2 id="friends-in" class="settings__label">{words.incoming}</h2>
            <ul class="friends__list">
              {#each page.incoming as person (person.id)}
                <li class="friends__person">
                  <FriendFace {person} />
                  <span class="friends__name">{person.name}</span>
                  <button class="button button--solid corner" type="button" disabled={busy} onclick={() => void act(() => friendsAnswer(person.id, true))}>
                    {words.accept}
                  </button>
                  <button class="button button--line corner" type="button" disabled={busy} onclick={() => void act(() => friendsAnswer(person.id, false))}>
                    {words.decline}
                  </button>
                </li>
              {/each}
            </ul>
          </section>
        {/if}

        <section class="friends__group" aria-labelledby="friends-all">
          <h2 id="friends-all" class="settings__label">{words.title}</h2>
          {#if page.friends.length === 0}
            <p class="friends__line">{words.none}</p>
          {:else}
            <ul class="friends__list">
              {#each page.friends as friend (friend.id)}
                <li class="friends__person">
                  <FriendFace person={friend} />
                  <span class="friends__text">
                    <span class="friends__name">{friend.name}</span>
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
                  </span>
                  {#if friend.hosting !== null && friend.hosting.people < friend.hosting.seats}
                    <button class="button button--solid corner" type="button" onclick={() => onjoinhost(friend.id)}>
                      {words.join}
                    </button>
                  {/if}
                  <button class="button button--quiet corner" type="button" disabled={busy} onclick={() => (removing = { id: friend.id, name: friend.name })}>
                    {words.remove}
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </section>

        {#if page.outgoing.length > 0}
          <section class="friends__group" aria-labelledby="friends-out">
            <h2 id="friends-out" class="settings__label">{words.outgoing}</h2>
            <ul class="friends__list">
              {#each page.outgoing as person (person.id)}
                <li class="friends__person">
                  <FriendFace {person} />
                  <span class="friends__name">{person.name}</span>
                  <button class="button button--line corner" type="button" disabled={busy} onclick={() => void act(() => friendsRemove(person.id))}>
                    {words.takeBack}
                  </button>
                </li>
              {/each}
            </ul>
          </section>
        {/if}
      {/if}
    {/if}

    {#if removing !== null}
      {@const gone = removing}
      <Question
        title={words.removeTitle(gone.name)}
        line={words.removeLine}
        confirm={words.removeYes}
        cancel={words.removeNo}
        onconfirm={() => {
          removing = null;
          void act(() => friendsRemove(gone.id));
        }}
        oncancel={() => (removing = null)}
      />
    {/if}
  </div>
</div>

<style>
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
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.18em;
    font-weight: 600;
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
