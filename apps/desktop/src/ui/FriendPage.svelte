<!-- <wtl> project: orca | file: apps/desktop/src/ui/FriendPage.svelte | author: watchthelight </wtl> -->
<!-- One friend in the Friends tab (2.1): hours together, Pods, the first time, songs both
     loved, the streak, and with shared stats on both sides the top tracks and artists. Without
     shared stats the numbers are this computer's own count, and say so. Remove at the end. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { body } from "../lib/enter";
  import { dayOf, hoursOf, type Friend, type FriendStats } from "../lib/friends";
  import { friends as words } from "../strings/friends";
  import FriendFace from "./FriendFace.svelte";
  import Icon from "./Icon.svelte";

  let {
    friend,
    load,
    onback,
    onremove,
    busy = false,
  }: {
    friend: Friend;
    load: (id: string) => Promise<FriendStats>;
    onback: () => void;
    onremove: () => void;
    busy?: boolean;
  } = $props();

  let stats = $state<FriendStats | null>(null);
  let failed = $state(false);

  async function read(): Promise<void> {
    failed = false;
    try {
      stats = await load(friend.id);
    } catch {
      failed = true;
    }
  }

  onMount(() => {
    void read();
  });

  const shared = $derived(stats?.shared ?? null);
  const local = $derived(stats?.local ?? null);
  const listened = $derived(shared?.listened_ms ?? local?.listened_ms ?? 0);
  const pods = $derived(shared?.pods ?? local?.pods ?? 0);
  const first = $derived(shared?.first_ms ?? (local !== null && local.first_ms > 0 ? local.first_ms : null));
  const loved = $derived(shared?.loved ?? stats?.local_loved ?? 0);
  const streak = $derived(shared?.streak ?? stats?.local_streak ?? 0);
  const longest = $derived(shared?.longest ?? stats?.local_longest ?? 0);
</script>

<section class="page" aria-labelledby="friend-page-title">
  <header class="page__head">
    <button class="icon-button corner" type="button" aria-label={words.back} title={words.back} onclick={onback}>
      <Icon name="arrow-left" />
    </button>
    <FriendFace person={friend} />
    <h2 id="friend-page-title" class="page__title">{words.pageTitle(friend.name)}</h2>
  </header>

  <!-- What is under the name waits for the numbers and arrives with them, as one. Shown at
       once, "Remove" stood right under the name and was pushed down when the numbers came. -->
  {#if failed || stats !== null}
  <div class="page__body" in:body>
  {#if failed}
    <p class="page__line" role="status">{words.statsFailed}</p>
    <button class="button button--line corner" type="button" onclick={() => void read()}>{words.retry}</button>
  {:else if stats !== null}
    {#if shared === null && local !== null}
      <p class="page__tag">{words.thisComputer}</p>
    {/if}
    {#if listened === 0 && pods === 0}
      <p class="page__line">{words.noStats}</p>
    {:else}
      <dl class="page__facts">
        <div><dt>{words.listened}</dt><dd>{hoursOf(listened)}</dd></div>
        <div><dt>{words.podsShared}</dt><dd>{pods}</dd></div>
        {#if first !== null}<div><dt>{words.firstTime}</dt><dd>{dayOf(first)}</dd></div>{/if}
        <div><dt>{words.lovedBoth}</dt><dd>{loved}</dd></div>
        <div><dt>{words.streakNow}</dt><dd>{streak}</dd></div>
        <div><dt>{words.streakLongest}</dt><dd>{longest}</dd></div>
      </dl>
      {#if shared !== null && shared.tracks.length > 0}
        <h3 class="page__label">{words.topTracks}</h3>
        <ol class="page__list">
          {#each shared.tracks as track, at (at)}
            <li><span class="page__strong">{track.title}</span> <span class="page__soft">{track.artist}, {hoursOf(track.ms)}</span></li>
          {/each}
        </ol>
      {/if}
      {#if shared !== null && shared.artists.length > 0}
        <h3 class="page__label">{words.topArtists}</h3>
        <ol class="page__list">
          {#each shared.artists as artist, at (at)}
            <li><span class="page__strong">{artist.artist}</span> <span class="page__soft">{hoursOf(artist.ms)}</span></li>
          {/each}
        </ol>
      {/if}
      {#if shared === null}
        <p class="page__line">{words.needsBoth}</p>
      {/if}
    {/if}
  {/if}

  <div class="page__end">
    <button class="button button--line corner" type="button" disabled={busy} onclick={onremove}>{words.remove}</button>
  </div>
  </div>
  {/if}
</section>

<style>
  .page {
    display: grid;
    gap: var(--s3);
  }

  .page__body {
    display: grid;
    gap: var(--s3);
  }

  .page__head {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .page__title {
    margin: 0;
    font: var(--text-strong);
  }

  .page__tag,
  .page__line,
  .page__soft {
    margin: 0;
    color: var(--fg-soft);
    font: var(--text-meta);
  }

  .page__facts {
    margin: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: var(--s3);
  }

  .page__facts dt {
    color: var(--fg-soft);
    font: var(--text-meta);
  }

  .page__facts dd {
    margin: 0;
    font: var(--text-strong);
  }

  .page__label {
    margin: 0;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .page__list {
    margin: 0;
    padding-left: var(--s4);
    display: grid;
    gap: 2px;
  }

  .page__strong {
    font-weight: 500;
  }

  .page__end {
    padding-top: var(--s2);
  }
</style>
