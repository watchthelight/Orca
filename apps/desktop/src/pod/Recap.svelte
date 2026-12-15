<!-- <wtl> project: orca | file: apps/desktop/src/pod/Recap.svelte | author: watchthelight </wtl> -->
<!-- The card at the end of a Pod (Orca 2.1): how many songs played, the top three, the one with
     most reactions and who added what. Built here from this side's queue; nothing is sent. -->
<script lang="ts">
  import { REACTIONS } from "../lib/pod";
  import type { Recap } from "../lib/recap";
  import { pod as words } from "../strings/pod";
  import Icon from "../ui/Icon.svelte";

  let { recap }: { recap: Recap } = $props();

  const ICONS = { love: "heart-on", fire: "fire", laugh: "laugh", wow: "wow" } as const;
</script>

<section class="recap surface corner" aria-label={words.recap.title}>
  <header class="recap__head">
    <h2 class="recap__title">{words.recap.title}</h2>
    <span class="note">{words.recap.played(recap.played)}</span>
  </header>

  {#if recap.most !== null}
    <div class="recap__most">
      <span class="note">{words.recap.most}</span>
      <span class="recap__track">{recap.most.title}</span>
      <span class="recap__by">{recap.most.artists}</span>
      <span class="recap__kinds">
        {#each REACTIONS as kind (kind)}
          {#if (recap.most.kinds[kind] ?? 0) > 0}
            <span class="recap__kind" aria-label={`${words.reactions.names[kind]} ${recap.most.kinds[kind]}`}>
              <Icon name={ICONS[kind]} size={14} />{recap.most.kinds[kind]}
            </span>
          {/if}
        {/each}
      </span>
    </div>
  {/if}

  <div class="recap__part">
    <span class="note">{words.recap.top}</span>
    <ol class="recap__list">
      {#each recap.top as track, at (at)}
        <li><span class="recap__track">{track.title}</span> <span class="recap__by">{track.artists}</span></li>
      {/each}
    </ol>
  </div>

  <div class="recap__part">
    <span class="note">{words.recap.added}</span>
    <ul class="recap__list">
      {#each recap.people as person, at (at)}
        <li title={person.titles.join(", ")}>
          <span class="recap__track">{person.name === "" ? words.recap.someone : person.name}</span>
          <span class="recap__by">{words.recap.count(person.titles.length)}</span>
        </li>
      {/each}
    </ul>
  </div>
</section>

<style>
  .recap {
    display: grid;
    gap: var(--s3);
    width: min(420px, 100%);
    padding: var(--s4);
    text-align: left;
  }

  .recap__head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--s2);
  }

  .recap__title {
    margin: 0;
    font: var(--text-strong);
  }

  .recap__most,
  .recap__part {
    display: grid;
    gap: 2px;
  }

  .recap__list {
    margin: 0;
    padding-left: var(--s4);
    display: grid;
    gap: 2px;
  }

  .recap__track {
    font-weight: 500;
  }

  .recap__by {
    color: var(--fg-soft);
    font: var(--text-meta);
  }

  .recap__kinds {
    display: flex;
    gap: var(--s2);
    color: var(--fg-soft);
    font: var(--text-meta);
  }

  .recap__kind {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
</style>
