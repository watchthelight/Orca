<!-- <wtl> project: orca | file: apps/desktop/src/ui/Doc.svelte | author: watchthelight </wtl> -->
<!-- A document that came with Orca, the privacy policy or the terms, drawn from lib/doc.ts as
     elements. Nothing in it is put into the page as markup. -->
<script lang="ts">
  import { parse, type Run } from "../lib/doc";

  let { source }: { source: string } = $props();

  const blocks = $derived(parse(source));
</script>

{#snippet line(runs: Run[])}
  {#each runs as run, index (index)}
    {#if run.code}<code>{run.text}</code>{:else if run.strong}<strong>{run.text}</strong>{:else}{run.text}{/if}
  {/each}
{/snippet}

<article class="doc">
  {#each blocks as block, index (index)}
    {#if block.kind === "h1"}
      <h1 class="doc__title">{@render line(block.runs)}</h1>
    {:else if block.kind === "h2"}
      <h2 class="doc__heading">{@render line(block.runs)}</h2>
    {:else if block.kind === "p"}
      <p class="doc__text">{@render line(block.runs)}</p>
    {:else if block.kind === "list"}
      <ul class="doc__list">
        {#each block.items as item, at (at)}
          <li>{@render line(item)}</li>
        {/each}
      </ul>
    {/if}
  {/each}
</article>

<style>
  .doc {
    display: grid;
    gap: var(--s3);
    max-width: 64ch;
    user-select: text;
    -webkit-user-select: text;
  }

  .doc__title {
    font: var(--text-heading);
    font-size: 20px;
    line-height: 28px;
  }

  .doc__heading {
    margin-top: var(--s3);
    font: var(--text-strong);
  }

  .doc__text,
  .doc__list {
    color: var(--fg-soft);
  }

  .doc__list {
    display: grid;
    gap: var(--s1);
    padding-left: var(--s5);
    list-style: disc;
  }

  .doc :global(strong) {
    color: var(--fg);
    font-weight: 600;
  }

  .doc :global(code) {
    font-family: var(--font-mono);
    font-size: 0.92em;
    overflow-wrap: anywhere;
  }
</style>
