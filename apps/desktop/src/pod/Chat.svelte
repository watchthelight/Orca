<!-- <wtl> project: orca | file: apps/desktop/src/pod/Chat.svelte | author: watchthelight </wtl> -->
<!-- The Pod's chat (Orca 2.1): one of the panels beside the stage, in the queue's place, like
     Add tracks, Sync and Phone. The chat button in the controls opens it. Lines go to everyone in
     the Pod over the Pod's own connection, and every side keeps them in memory only, until the
     Pod ends or it leaves (crates/session/src/chat.rs). It is drawn from the player's own parts:
     the panel head, the people row's picture and name, the queue's foot and the shared field. -->
<script lang="ts">
  import { pictureOf, reactionsOn, type ChatLine, type Participant, type PodView, type Refusal } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { pod as words } from "../strings/pod";
  import Avatar from "../ui/Avatar.svelte";
  import Icon from "../ui/Icon.svelte";

  let {
    view,
    link,
    onclose,
    onrefused,
  }: {
    view: PodView;
    link: PodLink;
    onclose: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  const MAX = 500;
  let text = $state("");
  let sending = $state(false);
  let failed = $state(false);
  let list = $state<HTMLElement | null>(null);
  let field = $state<HTMLInputElement | null>(null);

  const lines = $derived<ChatLine[]>(view.chat ?? []);
  const on = $derived(reactionsOn(view));

  /** Lines one after another from one person stand together under one picture and name. */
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

  // The newest line stays in view when one comes.
  $effect(() => {
    void lines.length;
    queueMicrotask(() => list?.scrollTo({ top: list.scrollHeight }));
  });

  $effect(() => {
    if (on) field?.focus();
  });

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

<section class="chat" aria-labelledby="chat-title">
  <header class="chat__head">
    <button class="icon-button corner" type="button" aria-label={words.chat.close} title={words.chat.close} onclick={onclose}>
      <Icon name="arrow-left" />
    </button>
    <h2 id="chat-title" class="chat__title">{words.chat.title}</h2>
  </header>

  {#if lines.length === 0}
    <div class="chat__empty">
      <p>{on ? words.chat.empty : words.chat.off}</p>
    </div>
  {:else}
    <ol class="chat__lines" bind:this={list} aria-live="polite">
      {#each groups as group (group.first.n)}
        {@const who = person(group.who)}
        <li class="chat__group">
          <Avatar
            name={who?.name ?? null}
            hue={who?.avatar.hue ?? 0}
            picture={pictureOf(view, group.who)}
            away={who === null}
          />
          <div class="chat__said">
            <span class="chat__name">{nameOf(group.who)}</span>
            {#each group.lines as line (line.n)}
              <p class="chat__line">{line.text}</p>
            {/each}
          </div>
        </li>
      {/each}
    </ol>
  {/if}

  <form
    class="chat__foot"
    onsubmit={(event) => {
      event.preventDefault();
      void send();
    }}
  >
    <input
      class="field corner"
      type="text"
      maxlength={MAX}
      autocomplete="off"
      aria-label={words.chat.field}
      aria-describedby={failed ? "chat-failed" : undefined}
      placeholder={on ? words.chat.field : words.chat.off}
      disabled={!on}
      bind:this={field}
      bind:value={text}
      onkeydown={(event) => {
        if (event.key === "Escape" && text === "") onclose();
      }}
    />
    <button
      class="icon-button corner"
      type="submit"
      aria-label={words.chat.send}
      title={words.chat.send}
      aria-disabled={!on || sending || text.trim() === ""}
    >
      <Icon name="send" />
    </button>
  </form>
  {#if failed}<p id="chat-failed" class="chat__failed" role="status">{words.chat.failed}</p>{/if}
</section>

<style>
  .chat {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto auto;
  }

  /* The same head as the other panels beside the stage. */
  .chat__head {
    display: flex;
    align-items: center;
    gap: var(--s1);
    height: 40px;
    margin-left: calc(-1 * var(--s1));
    min-width: 0;
  }

  .chat__title {
    font: var(--text-heading);
  }

  /* The queue's own list: its scroll bar, its edge. */
  .chat__lines {
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--rule) transparent;
    margin: 0;
    padding: var(--s3) 0 var(--s2);
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--s4);
  }

  .chat__empty {
    display: grid;
    align-content: center;
    justify-items: center;
    padding: 0 var(--s6);
    color: var(--fg-soft);
    text-align: center;
  }

  /* A picture and a name as in the row of people above the player. */
  .chat__group {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr);
    column-gap: var(--s3);
    align-items: start;
  }

  .chat__said {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .chat__name {
    font: var(--text-strong);
    line-height: 20px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chat__line {
    margin: 0;
    font: var(--text-body);
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }

  /* The queue's foot, with the shared field in it. */
  .chat__foot {
    display: flex;
    align-items: center;
    gap: var(--s1);
    padding-top: var(--s2);
  }

  .chat__failed {
    margin: var(--s1) 0 0;
    font: var(--text-meta);
    color: var(--fg-soft);
  }
</style>
