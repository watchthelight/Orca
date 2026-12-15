<!-- <wtl> project: orca | file: apps/desktop/src/pod/Chat.svelte | author: watchthelight </wtl> -->
<!-- The Pod's chat (Orca 2.1): a tab on the right edge of the player that opens into a panel
     over it. Lines go to everyone in the Pod over the Pod's own connection, and every side keeps
     them in memory only, until the Pod ends or it leaves (crates/session/src/chat.rs). Lines
     stand in plain rows under the sender's picture and name, in the order said; no bubbles. The
     panel comes and goes with the quick blur and does not move anything else. -->
<script lang="ts">
  import { label as quickBlur } from "../lib/enter";
  import { pictureOf, reactionsOn, type ChatLine, type Participant, type PodView, type Refusal } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { pod as words } from "../strings/pod";
  import Avatar from "../ui/Avatar.svelte";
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

  const MAX = 500;
  let open = $state(false);
  let text = $state("");
  let sending = $state(false);
  let failed = $state(false);
  /** The last line seen with the panel open. */
  let seen = $state(0);
  let list = $state<HTMLElement | null>(null);
  let field = $state<HTMLInputElement | null>(null);

  const lines = $derived<ChatLine[]>(view.chat ?? []);
  const on = $derived(reactionsOn(view));
  const unread = $derived(open ? 0 : lines.filter((l) => l.n > seen && l.who !== view.you).length);

  /** Consecutive lines of one person stand together under one face and name. */
  const groups = $derived.by(() => {
    const out: { who: ChatLine["who"]; first: ChatLine; lines: ChatLine[] }[] = [];
    for (const line of lines) {
      const last = out.at(-1);
      if (last !== undefined && last.who === line.who) last.lines.push(line);
      else out.push({ who: line.who, first: line, lines: [line] });
    }
    return out;
  });

  function person(who: ChatLine["who"]): Participant | null {
    return [view.host, ...view.guests].find((p) => p !== null && p.id === who) ?? null;
  }

  function nameOf(who: ChatLine["who"]): string {
    if (who === view.you) return words.chat.you;
    return person(who)?.name ?? words.chat.someone;
  }

  // While open, everything is seen, and the newest line stays in view when one comes.
  $effect(() => {
    const newest = lines.at(-1)?.n ?? 0;
    if (!open) return;
    seen = newest;
    queueMicrotask(() => list?.scrollTo({ top: list.scrollHeight }));
  });

  function toggle(): void {
    open = !open;
    if (open) queueMicrotask(() => field?.focus());
  }

  async function send(): Promise<void> {
    const said = text.trim();
    if (said === "" || sending || !on) return;
    sending = true;
    failed = false;
    const refusal = await link.send({ do: "chat", text: said });
    sending = false;
    if (refusal !== null) {
      failed = true;
      onrefused(refusal);
      return;
    }
    text = "";
  }
</script>

<div class="chat" class:chat--open={open}>
  <button
    class="chat__tab corner"
    type="button"
    aria-expanded={open}
    aria-label={open ? words.chat.close : unread > 0 ? words.chat.openWith(unread) : words.chat.open}
    title={open ? words.chat.close : words.chat.open}
    onclick={toggle}
  >
    <Icon name="chat" size={16} />
    {#if unread > 0}<span class="chat__count" aria-hidden="true">{unread > 99 ? "99+" : unread}</span>{/if}
  </button>

  {#if open}
    <section class="chat__panel corner" aria-label={words.chat.title} transition:quickBlur>
      <header class="chat__head">
        <h2 class="chat__title">{words.chat.title}</h2>
      </header>
      <div class="chat__lines" bind:this={list} aria-live="polite">
        {#if lines.length === 0}
          <p class="chat__empty">{on ? words.chat.empty : words.chat.off}</p>
        {/if}
        {#each groups as group (group.first.n)}
          {@const who = person(group.who)}
          <div class="chat__group">
            <Avatar name={who?.name ?? null} hue={who?.avatar.hue ?? 0} picture={pictureOf(view, group.who)} size={24} />
            <div class="chat__said">
              <span class="chat__name">{nameOf(group.who)}</span>
              {#each group.lines as line (line.n)}
                <p class="chat__line">{line.text}</p>
              {/each}
            </div>
          </div>
        {/each}
      </div>
      <form
        class="chat__entry"
        onsubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <input
          class="field corner chat__field"
          type="text"
          maxlength={MAX}
          autocomplete="off"
          aria-label={words.chat.field}
          placeholder={on ? words.chat.field : words.chat.off}
          disabled={!on}
          bind:this={field}
          bind:value={text}
          onkeydown={(event) => {
            if (event.key === "Escape") open = false;
          }}
        />
        <button
          class="icon-button corner chat__send"
          type="submit"
          aria-label={words.chat.send}
          title={words.chat.send}
          disabled={!on || sending || text.trim() === ""}
        >
          <Icon name="send" size={18} />
        </button>
      </form>
      {#if failed}<p class="chat__failed" role="status">{words.chat.failed}</p>{/if}
    </section>
  {/if}
</div>

<style>
  /* The tab and the panel stand over the right edge of the player; nothing else moves. */
  .chat {
    position: absolute;
    inset: 0 0 0 auto;
    display: flex;
    align-items: center;
    pointer-events: none;
    z-index: 3;
  }

  .chat__tab {
    pointer-events: auto;
    position: relative;
    display: grid;
    place-items: center;
    /* It fits the player's right margin (24 pixels), so it covers none of the queue. */
    width: 20px;
    height: 48px;
    margin-right: 2px;
    border: 1px solid var(--rule-soft);
    background: var(--panel);
    color: var(--fg-soft);
    cursor: pointer;
    transition:
      color var(--t-state) var(--ease-ambient),
      transform var(--t-press) var(--ease-enter);
  }

  .chat__tab:hover {
    color: var(--fg);
  }

  .chat__tab:active {
    transform: scale(0.97);
  }

  .chat--open .chat__tab {
    color: var(--fg);
  }

  .chat__count {
    position: absolute;
    top: -10px;
    right: -1px;
    min-width: 18px;
    height: 18px;
    padding: 0 4px;
    border-radius: 9px;
    background: var(--solid);
    color: var(--on-solid);
    display: grid;
    place-items: center;
    font: var(--text-meta);
    font-variant-numeric: tabular-nums;
  }

  .chat__panel {
    pointer-events: auto;
    align-self: stretch;
    order: -1;
    width: min(300px, 70cqw);
    margin: var(--s2) var(--s1) var(--s2) 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto auto;
    border: 1px solid var(--rule-soft);
    background: var(--panel);
  }

  /* Over a cover the panel's ground is the cover's own dark, so the words stay legible. */
  :global(.app[data-env="luminous"]) .chat__panel,
  :global(.app[data-env="luminous"]) .chat__tab {
    background: rgb(24 29 32 / 0.92);
  }

  .chat__head {
    padding: var(--s3) var(--s3) var(--s2);
    border-bottom: 1px solid var(--rule-soft);
  }

  .chat__title {
    margin: 0;
    font: var(--text-strong);
  }

  .chat__lines {
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--rule) transparent;
    padding: var(--s3);
    display: flex;
    flex-direction: column;
    gap: var(--s3);
  }

  .chat__empty,
  .chat__failed {
    margin: 0;
    color: var(--fg-soft);
    font: var(--text-meta);
  }

  .chat__failed {
    padding: 0 var(--s3) var(--s2);
  }

  .chat__group {
    display: grid;
    grid-template-columns: 24px minmax(0, 1fr);
    gap: var(--s2);
    align-items: start;
  }

  .chat__said {
    display: grid;
    gap: 2px;
    min-width: 0;
  }

  .chat__name {
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg-soft);
    line-height: 24px;
  }

  .chat__line {
    margin: 0;
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }

  .chat__entry {
    display: flex;
    gap: var(--s1);
    padding: var(--s2) var(--s3) var(--s3);
    border-top: 1px solid var(--rule-soft);
  }

  .chat__field {
    flex: 1;
    min-width: 0;
  }

  @media (prefers-reduced-motion: reduce) {
    .chat__tab {
      transition: none;
    }

    .chat__tab:active {
      transform: none;
    }
  }
</style>
