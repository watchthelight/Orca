<!-- <wtl> project: orca | file: apps/desktop/src/screens/Invite.svelte | author: watchthelight </wtl> -->
<!-- Hosting, before the friend is there: who is in the Pod, the code to read out, and the two
     things to copy. When somebody asks to come in, the code makes room for the question. -->
<script lang="ts">
  import { body, soft } from "../lib/enter";
  import { linkToCopy } from "../lib/invite";
  import { linkShorten } from "../lib/shell";
  import { matchDigits, pictureOf, podIsFull, type PodView, type Refusal } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { pod as words } from "../strings/pod";
  import Avatar from "../ui/Avatar.svelte";

  let {
    view,
    link,
    onleave,
    onrefused,
  }: {
    view: PodView;
    link: PodLink;
    /** Ends the Pod. */
    onleave: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  /** What the last copy did, in words, until the next one. */
  let said = $state<string | null>(null);
  let saidTimer: ReturnType<typeof setTimeout> | undefined;

  /**
   * The Pod as it stood when Let in was pressed. The player takes this face's place the
   * moment the friend is in (screens/Pod.svelte), and this face fades away as it was: the
   * question it showed, not the Pod code that the answered question leaves behind, which was
   * on show at full strength for a moment before the face had gone. Inert meanwhile.
   */
  let held = $state.raw<PodView | null>(null);
  let heldTimer: ReturnType<typeof setTimeout> | undefined;
  const seen = $derived(held ?? view);

  async function admit(): Promise<void> {
    held = view;
    clearTimeout(heldTimer);
    // Should the player not come, the face is this Pod's again.
    heldTimer = setTimeout(() => (held = null), 2500);
    const refusal = await link.send({ do: "answer", admit: true });
    if (refusal === null) return;
    clearTimeout(heldTimer);
    held = null;
    onrefused(refusal);
  }

  const host = $derived(seen.host);
  const guests = $derived(seen.guests);
  /** More than three places in the row: they go into a grid of four, without the lines. */
  const crowded = $derived(1 + guests.length + (podIsFull(guests) ? 0 : 1) > 3);
  const size = $derived(crowded ? 40 : 56);
  const asking = $derived(seen.asking);
  const invitation = $derived(seen.invitation);
  /** Which block stands under the people: a change of it is one crossing in one place. */
  const block = $derived(
    asking !== null ? "asks" : podIsFull(guests) ? "full" : invitation !== null ? "invites" : "none",
  );
  const notice = $derived(
    invitation?.notice === null || invitation?.notice === undefined
      ? null
      : words.inviteNotices[invitation.notice],
  );

  async function ask(command: Parameters<PodLink["send"]>[0]): Promise<void> {
    const refusal = await link.send(command);
    if (refusal !== null) onrefused(refusal);
  }

  async function copy(text: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      say(words.copied);
    } catch (error) {
      say(words.notCopied(error instanceof Error ? error.message : String(error)));
    }
  }

  /**
   * Copies the short link (lib/shell.ts, short_link.rs), or the long one when the short one
   * cannot be made: the long link works without the report service.
   */
  async function copyLink(long: string): Promise<void> {
    let text = linkToCopy(long);
    try {
      text = await linkShorten(long);
    } catch {
      // The long link it is.
    }
    await copy(text);
  }

  function say(text: string): void {
    said = text;
    clearTimeout(saidTimer);
    saidTimer = setTimeout(() => (said = null), 2400);
  }

  $effect(() => () => {
    clearTimeout(saidTimer);
    clearTimeout(heldTimer);
  });
</script>

<div class="middle">
  <div class="invite" inert={held !== null} transition:soft|global>
    <div class="invite__people" class:invite__people--many={crowded}>
      {#if host !== null}
        <div class="invite__person">
          <Avatar name={host.name} hue={host.avatar.hue} picture={pictureOf(seen, host.id)} {size} />
          <span class="invite__name">{host.name}</span>
          <span class="invite__line">{words.roleLine(words.services[host.provider], "host")}</span>
        </div>
      {/if}
      {#each guests as guest (guest.id)}
        <span class="invite__between" aria-hidden="true"></span>
        <div class="invite__person">
          <Avatar name={guest.name} hue={guest.avatar.hue} picture={pictureOf(seen, guest.id)} {size} />
          <span class="invite__name">{guest.name}</span>
          <span class="invite__line">{words.services[guest.provider]}</span>
        </div>
      {/each}
      {#if !podIsFull(guests)}
        <span class="invite__between" aria-hidden="true"></span>
        <div class="invite__person">
          {#if asking !== null}
            <Avatar name={asking.name} hue={asking.avatar.hue} {size} away />
            <span class="invite__name">{asking.name}</span>
            <span class="invite__line">{words.services[asking.provider]}</span>
          {:else}
            <Avatar {size} />
            <span class="invite__line invite__line--alone">{words.emptySeat}</span>
          {/if}
        </div>
      {/if}
    </div>

    <!-- The question, or the code and the link: one takes the other's place where it stands,
         the two crossing once. The one that leaves lies over the new one and takes no room. -->
    <div class="invite__blocks">
    {#key block}
    <div class="invite__which" transition:body>
    {#if asking !== null}
      <div class="invite__block" role="group" aria-labelledby="invite-asks">
        <p id="invite-asks" class="invite__label">{words.wantsToJoin(asking.name)}</p>
        <p class="code">{matchDigits(asking.match_number)}</p>
        <p class="note invite__under">{words.sameNumberAtFriend}</p>
        <div class="invite__pair">
          <button
            class="button button--solid corner invite__action"
            type="button"
            onclick={() => void admit()}
          >
            {words.admit}
          </button>
          <button
            class="button button--line corner invite__action"
            type="button"
            onclick={() => void ask({ do: "answer", admit: false })}
          >
            {words.decline}
          </button>
        </div>
      </div>
    {:else if podIsFull(guests)}
      <p class="invite__label">{words.podIsFull}</p>
    {:else if invitation !== null}
      <div class="invite__block">
        {#if invitation.code !== null}
          <p class="invite__label">{words.podCode}</p>
          <p class="code">{invitation.code}</p>
        {:else}
          <p class="invite__label">{notice ?? words.podCode}</p>
        {/if}
        <div class="invite__pair">
          {#if invitation.link !== null}
            {@const address = linkToCopy(invitation.link)}
            <button
              class="button button--solid corner invite__action"
              type="button"
              onclick={() => void copyLink(invitation.link ?? address)}
            >
              {words.copyLink}
            </button>
          {:else}
            <button
              class="button button--solid corner invite__action"
              type="button"
              onclick={() => void ask({ do: "new_link" })}
            >
              {words.newLink}
            </button>
          {/if}
          {#if invitation.code !== null}
            {@const code = invitation.code}
            <button
              class="button button--line corner invite__action"
              type="button"
              onclick={() => void copy(code)}
            >
              {words.copyCode}
            </button>
          {:else}
            <button
              class="button button--line corner invite__action"
              type="button"
              onclick={() => void ask({ do: "new_code" })}
            >
              {words.newCode}
            </button>
          {/if}
        </div>
        <p class="note invite__under" role="status">
          {said ?? (invitation.code !== null ? notice : null) ?? ""}
        </p>
        <button
          class="invite__switch"
          type="button"
          role="switch"
          aria-checked={seen.confirm_everyone}
          title={words.askFirstTip}
          onclick={() => void ask({ do: "confirm_everyone", on: !seen.confirm_everyone })}
        >
          <span class="invite__track" aria-hidden="true"></span>
          {words.askFirst}
        </button>
      </div>
    {/if}
    </div>
    {/key}
    </div>
  </div>

  <footer class="invite__foot">
    <button class="button button--quiet corner" type="button" onclick={onleave}>
      {words.endPod}
    </button>
    {#if !podIsFull(guests) && asking === null}
      <span class="invite__state">
        <span class="invite__dot" aria-hidden="true"></span>
        {words.waitingForFriend}
      </span>
    {/if}
  </footer>
</div>

<style>
  .invite {
    width: 320px;
    display: grid;
    justify-items: center;
    gap: var(--s10);
  }

  /* Host, then each guest, then the free seat while there is one, joined by dotted lines. With
     more than three places they stand in rows of four and the lines go: a line that breaks with
     the row would join two people who are not next to each other. */
  .invite__people {
    display: flex;
    width: 100%;
  }

  .invite__person {
    flex: 1 1 0;
    display: grid;
    justify-items: center;
    align-content: start;
    min-width: 0;
  }

  .invite__people--many {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    row-gap: var(--s4);
  }

  .invite__people--many .invite__between {
    display: none;
  }

  .invite__between {
    flex: 0 0 44px;
    height: 0;
    margin-top: 28px;
    border-top: 2px dotted var(--rule);
  }

  .invite__name {
    max-width: 100%;
    margin-top: var(--s3);
    font: var(--text-strong);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .invite__line {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .invite__line--alone {
    margin-top: var(--s3);
    font: var(--text-body);
  }

  /* As high as the block with the code, the link and the switch (16 + 48 + 72 + 28 + 40),
     whichever block stands in it: the question is 52 px shorter, and the people above stood
     26 px lower while it was asked, and jumped when it was answered. */
  .invite__blocks {
    position: relative;
    width: 100%;
    min-height: 204px;
    display: grid;
    align-content: start;
  }

  .invite__which {
    width: 100%;
    display: grid;
    justify-items: center;
  }

  .invite__which:global([inert]) {
    position: absolute;
    inset: 0 0 auto;
  }

  .invite__block {
    width: 100%;
    display: grid;
    justify-items: center;
  }

  .invite__label {
    font: var(--text-meta);
    color: var(--fg-soft);
    text-align: center;
  }

  .invite__block .code {
    margin-top: var(--s1);
  }

  .invite__pair {
    width: 100%;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s3);
    margin-top: var(--s6);
  }

  .invite__action {
    --r: 12px;
    height: 48px;
    font: var(--text-action);
  }

  .invite__under {
    min-height: 16px;
    margin-top: var(--s3);
    text-align: center;
  }

  .invite__block .code + .invite__under {
    margin-top: 0;
  }

  .invite__switch {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin-top: var(--s4);
    padding: var(--s1) var(--s2);
    border: 0;
    background: none;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .invite__switch:hover {
    color: var(--fg);
  }

  .invite__track {
    position: relative;
    width: 28px;
    height: 16px;
    border: 1px solid var(--rule);
    border-radius: 8px;
    transition: background-color var(--t-press) var(--ease);
  }

  .invite__track::after {
    content: "";
    position: absolute;
    inset: 2px auto 2px 2px;
    width: 10px;
    border-radius: 50%;
    background: var(--fg-soft);
    transition: translate var(--t-press) var(--ease);
  }

  .invite__switch[aria-checked="true"] .invite__track {
    border-color: var(--solid);
    background: var(--solid);
  }

  .invite__switch[aria-checked="true"] .invite__track::after {
    background: var(--on-solid);
    translate: 12px 0;
  }

  .invite__foot {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 44px;
    padding: 0 var(--s5) var(--s3) var(--s3);
  }

  .invite__state {
    display: flex;
    align-items: center;
    gap: var(--s2);
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .invite__dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--presence);
  }

  @media (prefers-reduced-motion: reduce) {
    .invite__track,
    .invite__track::after {
      transition: none;
    }
  }

  /* The second seat changes as somebody asks, arrives or leaves. What sits in it fades in. */
  .invite__person > :global(*) {
    transition: opacity var(--t-enter) var(--ease-enter);
  }

  @starting-style {
    .invite__person > :global(*) {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .invite__person > :global(*) {
      transition: none;
    }
  }
</style>
