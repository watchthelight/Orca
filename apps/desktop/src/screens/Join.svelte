<!-- <wtl> project: orca | file: apps/desktop/src/screens/Join.svelte | author: watchthelight </wtl> -->
<!-- Joining: one field for the Pod code or the invitation link the host sent, and under it the
     Pods their hosts listed, for anyone with friends on to ask to join. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { pod as words } from "../strings/pod";
  import Icon from "../ui/Icon.svelte";
  import FriendFace from "../ui/FriendFace.svelte";
  import { friendsState, listedPods, reason as why } from "../lib/shell";
  import type { ListedPod } from "../lib/friends";
  import { friends as friendWords } from "../strings/friends";

  let {
    text = $bindable(),
    notice,
    busy,
    onjoin,
    onaskhost,
    onback,
  }: {
    /** What has been typed. It outlives the screen, so a failed try can be corrected. */
    text: string;
    /** Why the last try did not work, in words, or null. */
    notice: string | null;
    busy: boolean;
    onjoin: (invitation: string) => void;
    /** Asks the host of a listed Pod to let this person in. */
    onaskhost: (host: string) => void;
    onback: () => void;
  } = $props();

  let field = $state<HTMLInputElement | null>(null);

  /** Null while friends are off; the listed Pods once read. */
  let listed = $state<ListedPod[] | null>(null);
  let friendsOn = $state(false);
  let listNotice = $state<string | null>(null);

  async function loadListed(): Promise<void> {
    listNotice = null;
    friendsOn = (await friendsState().catch(() => null))?.on === true;
    if (!friendsOn) return;
    try {
      listed = await listedPods();
    } catch (error) {
      listNotice = friendWords.failed(why(error));
    }
  }

  onMount(() => {
    field?.focus();
    void loadListed();
  });
</script>

<div class="middle">
  <div class="join">
  <form
    class="middle__column"
    onsubmit={(event) => {
      event.preventDefault();
      if (text.trim() !== "" && !busy) onjoin(text.trim());
    }}
  >
    <header class="middle__head">
      <button
        class="icon-button corner"
        type="button"
        aria-label={words.back}
        title={words.back}
        onclick={onback}
      >
        <Icon name="arrow-left" />
      </button>
      <h1 class="middle__title">{words.joinTitle}</h1>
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
    >
      {busy ? words.connecting : words.join}
    </button>
  </form>
  <section class="middle__column hosted" aria-labelledby="hosted-title">
    <div class="hosted__head">
      <h2 id="hosted-title" class="join__label">{friendWords.hostedTitle}</h2>
      {#if friendsOn}
        <button class="button button--quiet corner" type="button" onclick={() => void loadListed()}>
          {friendWords.refresh}
        </button>
      {/if}
    </div>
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
              disabled={busy || pod.people >= pod.seats}
              onclick={() => onaskhost(pod.host.id)}
            >
              {friendWords.join}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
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
</style>
