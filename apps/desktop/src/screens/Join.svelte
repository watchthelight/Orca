<!-- <wtl> project: orca | file: apps/desktop/src/screens/Join.svelte | author: watchthelight </wtl> -->
<!-- Joining: one field for the Pod code or the invitation link the host sent, and under it the
     Pods their hosts listed, for anyone with friends on to ask to join.

     Connecting has no screen of its own. The Join button carries it: a Pod that answers at once
     is simply shown, and one that takes longer than a moment (WAIT_MS) turns the button's label
     to "Connecting" where it stands, with Cancel in the head of the form. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { body, soft } from "../lib/enter";
  import { keep, known } from "../lib/known";
  import { WAIT_MS } from "../lib/motion";
  import { pod as words } from "../strings/pod";
  import Swap from "../ui/Swap.svelte";
  import Icon from "../ui/Icon.svelte";
  import FriendFace from "../ui/FriendFace.svelte";
  import { friendsState, listedPods, reason as why } from "../lib/shell";
  import type { FriendsState, ListedPod } from "../lib/friends";
  import { friends as friendWords } from "../strings/friends";

  let {
    text = $bindable(),
    notice,
    busy,
    connecting = false,
    onjoin,
    onaskhost,
    onback,
    oncancel = undefined,
  }: {
    /** What has been typed. It outlives the screen, so a failed try can be corrected. */
    text: string;
    /** Why the last try did not work, in words, or null. */
    notice: string | null;
    /** The last Pod is still being closed, so the next cannot begin yet. */
    busy: boolean;
    /** The Pod was asked for and has not answered yet. */
    connecting?: boolean;
    /** Gives up the connection that is being made. */
    oncancel?: (() => void) | undefined;
    onjoin: (invitation: string) => void;
    /** Asks the host of a listed Pod to let this person in. */
    onaskhost: (host: string) => void;
    onback: () => void;
  } = $props();

  let field = $state<HTMLInputElement | null>(null);

  /** Null while friends are off; the listed Pods once read. */
  let listed = $state<ListedPod[] | null>(null);
  /** Whether friends are on, from what the app read when it started (lib/known.ts). */
  const before = known<FriendsState>("friends-state");
  let friendsOn = $state(before?.on === true);
  let listNotice = $state<string | null>(null);
  /** The first reading is in: with friends off there is nothing more to read. */
  let listedReady = $state(before !== undefined && !before.on);

  async function loadListed(): Promise<void> {
    listNotice = null;
    friendsOn = (await keep("friends-state", friendsState).catch(() => null))?.on === true;
    if (friendsOn) {
      try {
        listed = await listedPods();
      } catch (error) {
        listNotice = friendWords.failed(why(error));
      }
    }
    listedReady = true;
  }

  /** The connection has taken long enough that the screen says it is waiting. */
  let waiting = $state(false);
  $effect(() => {
    if (!connecting) {
      waiting = false;
      return;
    }
    const timer = setTimeout(() => (waiting = true), WAIT_MS);
    return () => clearTimeout(timer);
  });

  onMount(() => {
    field?.focus();
    void loadListed();
  });
</script>

<div class="middle">
  <div class="join" class:join--waiting={waiting} transition:soft|global>
  <form
    class="middle__column"
    onsubmit={(event) => {
      event.preventDefault();
      if (text.trim() !== "" && !busy && !connecting) onjoin(text.trim());
    }}
  >
    <header class="middle__head">
      <button
        class="icon-button corner"
        type="button"
        aria-label={words.back}
        title={words.back}
        onclick={() => {
          if (connecting) oncancel?.();
          else onback();
        }}
      >
        <Icon name="arrow-left" />
      </button>
      <h1 class="middle__title">{words.joinTitle}</h1>
      <button
        class="button button--quiet corner join__cancel"
        type="button"
        inert={!waiting}
        onclick={() => oncancel?.()}
      >
        {words.cancel}
      </button>
    </header>
    <input
      class="field corner"
      type="text"
      spellcheck="false"
      autocomplete="off"
      autocapitalize="characters"
      aria-label={words.joinField}
      aria-describedby={notice === null ? undefined : "join-notice"}
      placeholder={words.joinField}
      readonly={connecting}
      bind:this={field}
      bind:value={text}
    />
    <p id="join-notice" class="note join__notice" class:join__notice--empty={notice === null} role="status">
      {notice ?? ""}
    </p>
    <button
      class="button button--solid corner middle__action"
      type="submit"
      disabled={text.trim() === "" || busy}
      aria-busy={connecting}
    >
      <Swap text={waiting ? words.connecting : words.join} />
    </button>
    <p class="sr" role="status">{waiting ? words.connecting : ""}</p>
  </form>
  <section class="middle__column hosted join__rest" aria-labelledby="hosted-title" inert={connecting}>
    <div class="hosted__head">
      <h2 id="hosted-title" class="join__label">{friendWords.hostedTitle}</h2>
      {#if friendsOn}
        <button class="button button--quiet corner" type="button" onclick={() => void loadListed()}>
          {friendWords.refresh}
        </button>
      {/if}
    </div>
    <!-- What is said under the heading comes once it is known, and takes the room of one line
         whatever it is: the screen is centered, and a list that made it taller moved the
         field above it. The rows hang under that line. -->
    <div class="hosted__body">
    {#if listedReady}
    <div class="hosted__said" in:body>
    {#if !friendsOn}
      <p class="note">{friendWords.hostedOff}</p>
    {:else if listNotice !== null}
      <p class="note" role="status">{listNotice}</p>
    {:else if listed !== null && listed.length === 0}
      <p class="note">{friendWords.hostedNone}</p>
    {:else if listed !== null}
      <p class="note">{friendWords.hostedLine}</p>
      <ul class="hosted__list">
        {#each listed as pod (pod.host.id)}
          <li class="hosted__pod">
            <FriendFace person={pod.host} size={32} />
            <span class="hosted__text">
              <span class="hosted__name">{pod.host.name}</span>
              <span class="hosted__sub">
                {friendWords.service(pod.provider)}, {friendWords.seats(pod.people, pod.seats)}{pod.friend ? `, ${friendWords.friendTag}` : ""}
              </span>
            </span>
            <button
              class="button button--line corner"
              type="button"
              disabled={busy || connecting || pod.people >= pod.seats}
              onclick={() => onaskhost(pod.host.id)}
            >
              {friendWords.join}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    </div>
    {/if}
    </div>
  </section>
  </div>
</div>

<style>
  /* A group's label stands under the screen's title in weight and size, as in Settings. */
  .join__label {
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg-soft);
  }

  .join__notice {
    color: var(--fg);
    user-select: text;
    -webkit-user-select: text;
  }
  /* Kept in the page while empty, so a screen reader announces the words when they come. */
  .join__notice--empty {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
  }
  /* The field and the list are one column, so the list follows the field. */
  .join {
    display: flex;
    flex-direction: column;
    gap: var(--s8);
  }
  .hosted__head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s3);
    /* The height of Refresh, which is there only with friends on. */
    min-height: 32px;
  }
  .hosted__body {
    height: 1lh;
    font: var(--text-meta);
  }
  .hosted__said {
    display: grid;
    gap: var(--s4);
  }
  .hosted__list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s3);
  }
  .hosted__pod {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-width: 0;
  }
  .hosted__text {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-width: 0;
  }
  .hosted__name,
  .hosted__sub {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hosted__name {
    font-weight: 600;
  }
  .hosted__sub {
    color: var(--fg-soft);
  }

  /* Cancel stands at the end of the head while the connection is being made. It has its place
     there all the time, so nothing moves when it shows. */
  .join__cancel {
    margin-left: auto;
    opacity: 0;
    transition: opacity var(--t-state) var(--ease);
  }

  .join--waiting .join__cancel {
    opacity: 1;
  }

  .join__rest {
    transition: opacity var(--t-state) var(--ease);
  }

  .join--waiting .join__rest {
    opacity: 0.45;
  }

  @media (prefers-reduced-motion: reduce) {
    .join__cancel,
    .join__rest {
      transition: none;
    }
  }
</style>
