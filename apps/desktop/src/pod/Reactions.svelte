<!-- <wtl> project: orca | file: apps/desktop/src/pod/Reactions.svelte | author: watchthelight </wtl> -->
<!-- Four reactions to the track that plays (Orca 2.1). Each shows how many gave it and whether
     this side did; a second press takes it back. A guest whose host is older sees them off,
     with the reason. -->
<script lang="ts">
  import { WAIT_MS } from "../lib/motion";
  import { REACTIONS, reactionsOn, type PodView, type Reaction, type Refusal } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { pod as words } from "../strings/pod";
  import Icon from "../ui/Icon.svelte";

  let {
    view,
    link,
    onrefused,
  }: {
    view: PodView;
    link: PodLink;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  const item = $derived(view.queue.current);
  const on = $derived(reactionsOn(view));
  /** The presses that are on their way, so a second one on the same reaction does not cross
   * the first. The other three stay as they are and can be pressed meanwhile. */
  const busy = new Set<Reaction>();
  /** The ones whose answer has taken long enough to be shown as waiting (lib/motion.ts,
   * WAIT_MS). An answer that comes sooner, as nearly all do, shows nothing. */
  let waiting = $state<Reaction[]>([]);

  function count(reaction: Reaction): number {
    return (item?.reactions ?? []).filter((r) => r.reaction === reaction).length;
  }

  function mine(reaction: Reaction): boolean {
    return (item?.reactions ?? []).some((r) => r.reaction === reaction && r.who === view.you);
  }

  const ICONS = { love: "heart", fire: "fire", laugh: "laugh", wow: "wow" } as const;

  async function press(reaction: Reaction): Promise<void> {
    if (item === null || busy.has(reaction)) return;
    busy.add(reaction);
    const late = setTimeout(() => (waiting = [...waiting, reaction]), WAIT_MS);
    const refusal = await link.send({ do: "react", item: item.id, reaction, on: !mine(reaction) });
    clearTimeout(late);
    busy.delete(reaction);
    waiting = waiting.filter((one) => one !== reaction);
    if (refusal !== null) onrefused(refusal);
  }
</script>

{#if item !== null}
  <div class="reactions" role="group" aria-label={words.reactions.group} title={on ? undefined : words.reactions.off}>
    {#each REACTIONS as reaction (reaction)}
      {@const n = count(reaction)}
      {@const own = mine(reaction)}
      <button
        class="reactions__one corner"
        class:reactions__one--mine={own}
        class:reactions__one--waiting={waiting.includes(reaction)}
        type="button"
        aria-pressed={own}
        aria-busy={waiting.includes(reaction)}
        aria-label={words.reactions.button(words.reactions.names[reaction], n, own)}
        title={on ? words.reactions.names[reaction] : words.reactions.off}
        disabled={!on}
        onclick={() => void press(reaction)}
      >
        <Icon name={own && reaction === "love" ? "heart-on" : ICONS[reaction]} size={18} />
        {#if n > 0}<span class="reactions__count">{n}</span>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .reactions {
    display: flex;
    gap: var(--s1);
    flex-wrap: wrap;
  }

  .reactions__one {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    /* Wide enough for the picture and a count, with or without one: a first reaction does
       not widen its button and push the others along. */
    width: 44px;
    height: 32px;
    padding: 0;
    --r: var(--r-row);
    border: 1px solid var(--rule-soft);
    background: transparent;
    color: var(--fg-soft);
    font: var(--text-meta);
    cursor: pointer;
    transition:
      background var(--t-state) var(--ease-ambient),
      color var(--t-state) var(--ease-ambient),
      opacity var(--t-state) var(--ease-ambient),
      transform var(--t-press) var(--ease-ambient);
  }

  .reactions__one:hover:not(:disabled) {
    background: var(--rule-soft);
    color: var(--fg);
  }

  .reactions__one:active:not(:disabled) {
    transform: scale(0.97);
  }

  .reactions__one--mine {
    border-color: var(--rule);
    background: var(--rule-soft);
    color: var(--fg);
  }

  .reactions__one:disabled {
    cursor: default;
    opacity: 0.5;
  }

  /* Only the one that was pressed waits, and only once its answer is late. */
  .reactions__one--waiting {
    opacity: 0.5;
  }

  .reactions__count {
    font-variant-numeric: tabular-nums;
  }

  @media (prefers-reduced-motion: reduce) {
    .reactions__one,
    .reactions__one:active:not(:disabled) {
      transition: none;
      transform: none;
    }
  }
</style>
