<!-- <wtl> project: orca | file: apps/desktop/src/pod/Queue.svelte | author: watchthelight </wtl> -->
<!-- The Pod queue: the track that plays, then what comes after it, in order. Both people work
     on the same list. What it shows is the host's list as last reported. A row that was just
     dragged is shown in its new place until the host has answered. -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { landing, makeRoom } from "../lib/drag";
  import { Reflow } from "../lib/reflow";
  import type { ArtSource } from "../lib/art";
  import {
    clock,
    others,
    seat,
    type ParticipantId,
    mine,
    minutes,
    pictureOf,
    theirs,
    type Item,
    type Place,
    type PodView,
    type Refusal,
    type RepeatMode,
  } from "../lib/pod";
  import { neighbourOf } from "../lib/queue";
  import { findFailure, type PodLink } from "../lib/session.svelte";
  import { jumpOff, queueOff } from "../lib/standing";
  import { pod as words } from "../strings/pod";
  import Avatar from "../ui/Avatar.svelte";
  import Cover from "../ui/Cover.svelte";
  import Icon from "../ui/Icon.svelte";

  let {
    view,
    art,
    link,
    onadd,
    onrefused,
  }: {
    view: PodView;
    art: ArtSource;
    link: PodLink;
    /** Opens the search for tracks. */
    onadd: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  let list = $state<HTMLElement | null>(null);
  /**
   * A row on its way: where it came from and the gap it is over, counted in rows, how far it
   * has been carried in pixels, and its height, which is the room its neighbours make for it.
   */
  let drag = $state<{
    id: string;
    from: number;
    to: number;
    dy: number;
    startY: number;
    startScroll: number;
    height: number;
  } | null>(null);
  /** For the one frame in which a drop lands, the rows take their places without a transition. */
  let settling = $state(false);
  const reflow = new Reflow(() => list);
  /** The order the person last made, kept until the host's list has moved on. */
  let made = $state<{ rev: number; order: string[] } | null>(null);
  let clearing = $state(false);
  /** The row a link is being pasted for, and what has been typed. */
  let attaching = $state<{ id: string; text: string; notice: string | null } | null>(null);
  let said = $state("");

  /** Why the queue cannot be changed from here, or null. */
  const queueReason = $derived(queueOff(view));
  const allowed = $derived(queueReason === null);
  const current = $derived(view.queue.current);
  const upcoming = $derived.by(() => {
    const rows = view.queue.upcoming;
    if (made === null || made.rev !== view.queue.rev) return rows;
    const byId = new Map(rows.map((row) => [row.id, row]));
    const ordered = made.order.flatMap((id) => byId.get(id) ?? []);
    return ordered.length === rows.length ? ordered : rows;
  });
  // Every change of order, from here, from the other side or from the host's answer, moves the
  // rows to their places: where they were drawn is noted before the list changes, and the
  // movement starts from there after it (lib/reflow.ts).
  const order = $derived([current?.id ?? "", ...upcoming.map((row) => row.id)].join(" "));
  $effect.pre(() => {
    void order;
    untrack(() => reflow.measure());
  });
  $effect(() => {
    void order;
    untrack(() => reflow.play());
  });

  const myService = $derived(words.services[view.player.provider]);
  const nextRepeat: Record<RepeatMode, RepeatMode> = { off: "queue", queue: "track", track: "off" };

  function person(id: ParticipantId): { name: string; hue: number; picture: string | null } | null {
    const who = seat(view, id);
    return who === null
      ? null
      : { name: who.name, hue: who.avatar.hue, picture: pictureOf(view, id) };
  }

  async function ask(command: Parameters<PodLink["send"]>[0]): Promise<boolean> {
    const refusal = await link.send(command);
    if (refusal !== null) onrefused(refusal);
    return refusal === null;
  }

  /** What a row says under its title. */
  function second(item: Item): string {
    if (item.mine.lookup === "unavailable") return words.unavailableOn(myService);
    if (item.mine.lookup === "offered" && item.mine.other !== null) {
      return words.otherRecording(item.mine.other.title);
    }
    // The others in the Pod who cannot play it, by name.
    const missing = others(view)
      .filter((person) => item.availability[person.id].state === "unavailable")
      .map((person) => person.name);
    if (missing.length > 0) return words.unavailableFor(words.together(missing));
    return item.track.artists.join(", ");
  }

  function troubled(item: Item): boolean {
    return (
      item.mine.lookup === "unavailable" ||
      item.mine.lookup === "offered" ||
      theirs(view, item.availability).some((their) => their.state === "unavailable") ||
      mine(view, item.availability).state === "unavailable"
    );
  }

  function placeAt(id: string, index: number): Place {
    const others = upcoming.filter((row) => row.id !== id);
    const before = others[index];
    const after = others[index - 1];
    if (after === undefined) return { at: "next" };
    if (before === undefined) return { at: "end" };
    return { at: "between", after: after.id, before: before.id };
  }

  async function moveTo(item: Item, index: number): Promise<void> {
    const others = upcoming.filter((row) => row.id !== item.id);
    const place = placeAt(item.id, index);
    const order = others.map((row) => row.id);
    order.splice(index, 0, item.id);
    made = { rev: view.queue.rev, order };
    said = words.moved(item.track.title, index + 1);
    if (!(await ask({ do: "move", item: item.id, place }))) made = null;
  }

  function grab(event: PointerEvent, item: Item, index: number): void {
    if (!allowed || event.button !== 0) return;
    event.preventDefault();
    // The handle keeps the pointer for the length of the drag. When the system takes it away,
    // because another window came to the front, say, the drag is over and nothing is moved.
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    const row = handle.closest<HTMLElement>("[data-upcoming]");
    drag = {
      id: item.id,
      from: index,
      to: index,
      dy: 0,
      startY: event.clientY,
      startScroll: list?.scrollTop ?? 0,
      height: row?.offsetHeight ?? 56,
    };
  }

  function dragged(event: PointerEvent): void {
    if (drag === null || list === null) return;
    // The gap is found from where the rows lie in the layout, not where they are drawn while
    // they make room, so the answer does not flicker as they move.
    const rows = Array.from(list.querySelectorAll<HTMLElement>("[data-upcoming]"));
    const y = event.clientY - list.getBoundingClientRect().top + list.scrollTop;
    let to = rows.length;
    for (const [index, row] of rows.entries()) {
      if (y < row.offsetTop + row.offsetHeight / 2) {
        to = index;
        break;
      }
    }
    // The row stays under the pointer, one to one.
    const dy = event.clientY - drag.startY + (list.scrollTop - drag.startScroll);
    drag = { ...drag, to, dy };
    // Near the upper or the lower edge the list moves along.
    const frame = list.getBoundingClientRect();
    if (event.clientY < frame.top + 28) list.scrollBy(0, -10);
    else if (event.clientY > frame.bottom - 28) list.scrollBy(0, 10);
  }

  /**
   * The row is let go. Where everything is drawn is noted first; then the rows take their new
   * places in one step and travel there from where they were: the dropped row from under the
   * pointer, its neighbours from the room they made, which is where they now belong.
   */
  function dropped(): void {
    if (drag === null) return;
    const { id, from, to } = drag;
    reflow.measure();
    settling = true;
    drag = null;
    const index = landing(from, to);
    const item = upcoming[from];
    if (index !== from && item !== undefined && item.id === id) void moveTo(item, index);
    void tick().then(() => {
      reflow.play();
      requestAnimationFrame(() => (settling = false));
    });
  }

  /** Where a row is drawn during a drag: carried, making room, or where it is. */
  function shift(id: string, index: number): string | undefined {
    if (drag === null) return undefined;
    if (id === drag.id) return `translateY(${drag.dy}px)`;
    const room = makeRoom(index, drag.from, drag.to, drag.height);
    return room === 0 ? undefined : `translateY(${room}px)`;
  }

  async function refocus(id: string): Promise<void> {
    await tick();
    list?.querySelector<HTMLElement>(`[data-id="${id}"] .row__main`)?.focus();
  }

  /** Removes a row and hands the focus to its neighbour, so the keyboard keeps its place. */
  async function removeRow(item: Item, index: number): Promise<void> {
    const next = neighbourOf(
      upcoming.map((row) => row.id),
      index,
    );
    if (!(await ask({ do: "remove", item: item.id }))) return;
    if (next !== null) await refocus(next);
    else document.getElementById("queue-add")?.focus();
  }

  function keyed(event: KeyboardEvent, item: Item, index: number): void {
    if (event.key === "Escape" && drag !== null) {
      drag = null;
      return;
    }
    const step = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : 0;
    if (step !== 0 && !event.altKey) {
      // Without Alt the arrows walk the list.
      const mains = Array.from(list?.querySelectorAll<HTMLElement>(".row__main") ?? []);
      const at = mains.indexOf(event.currentTarget as HTMLElement);
      const to = mains[at + step];
      if (to !== undefined) {
        event.preventDefault();
        to.focus();
      }
      return;
    }
    if (!allowed || index < 0) return;
    if (step !== 0) {
      event.preventDefault();
      const to = index + step;
      if (to < 0 || to >= upcoming.length) return;
      void moveTo(item, to).then(() => refocus(item.id));
    } else if (event.key === "Delete") {
      event.preventDefault();
      void removeRow(item, index);
    }
  }

  function jump(item: Item): void {
    if (current?.id === item.id || jumpOff(view) !== null) return;
    void ask({ do: "jump", item: item.id });
  }

  async function clear(): Promise<void> {
    clearing = false;
    if (!allowed) return;
    await ask({ do: "clear" });
  }

  async function attach(item: Item): Promise<void> {
    if (attaching === null || attaching.id !== item.id) return;
    const text = attaching.text.trim();
    if (text === "") return;
    try {
      const linked = await link.link(text);
      if (linked.link.provider !== view.player.provider) {
        attaching = { ...attaching, notice: words.refusal({ kind: "wrong_service" }) };
        return;
      }
      const refusal = await link.send({ do: "attach", item: item.id, link: linked.link });
      if (refusal === null) attaching = null;
      else attaching = { ...attaching, notice: words.refusal(refusal) };
    } catch (error) {
      attaching = { id: item.id, text, notice: words.findFailure(findFailure(error)) };
    }
  }
</script>

{#snippet row(item: Item, index: number)}
  {@const adder = person(item.added_by)}
  {@const isCurrent = index < 0}
  <li
    class="row corner"
    class:row--current={isCurrent}
    class:row--dragged={drag?.id === item.id}
    class:row--troubled={troubled(item)}
    data-id={item.id}
    data-upcoming={isCurrent ? undefined : ""}
    style:transform={isCurrent ? undefined : shift(item.id, index)}
  >
    <button
      class="row__main"
      type="button"
      aria-current={isCurrent ? "true" : undefined}
      aria-describedby="queue-keys"
      title={isCurrent ? undefined : (jumpOff(view) ?? undefined)}
      onclick={(event) => {
        if (event.detail === 0) jump(item);
      }}
      ondblclick={() => jump(item)}
      onkeydown={(event) => keyed(event, item, index)}
    >
      <!-- The address is part of the key: this side's lookup often finds the cover a moment after
           the row first shows, and the row has to ask again then. -->
      <Cover
        load={() => art.thumb(item.track, item.mine.artwork)}
        key={`${item.id} ${item.mine.artwork ?? ""}`}
      />
      <span class="row__text">
        <span class="row__title">{item.track.title}</span>
        <span class="row__by">{second(item)}</span>
      </span>
    </button>
    <span class="row__actions">
      {#if item.mine.lookup === "offered"}
        <button
          class="button button--quiet corner row__word"
          type="button"
          onclick={() => void ask({ do: "accept_alternative", item: item.id })}
        >
          {words.useIt}
        </button>
      {:else if item.mine.lookup === "unavailable" && view.player.provider !== "simulated"}
        <button
          class="button button--quiet corner row__word"
          type="button"
          onclick={() => (attaching = { id: item.id, text: "", notice: null })}
        >
          {words.pasteLink}
        </button>
      {/if}
      {#if allowed && !isCurrent}
        {#if index > 0}
          <button
            class="icon-button corner"
            type="button"
            aria-label={words.moveToTop}
            title={words.moveToTop}
            onclick={() => void moveTo(item, 0).then(() => refocus(item.id))}
          >
            <Icon name="top" size={18} />
          </button>
        {/if}
        <button
          class="icon-button corner"
          type="button"
          aria-label={words.remove}
          title={words.remove}
          onclick={() => void removeRow(item, index)}
        >
          <Icon name="x" size={18} />
        </button>
      {/if}
    </span>
    <span class="row__time">{clock(item.track.duration_ms)}</span>
    {#if adder !== null}
      <span class="row__adder" title={words.addedBy(adder.name)}>
        <Avatar name={adder.name} hue={adder.hue} picture={adder.picture} size={18} />
        <span class="sr">{words.addedBy(adder.name)}</span>
      </span>
    {/if}
    {#if isCurrent}
      <span class="row__mark"><Icon name="bars" size={18} /></span>
    {:else if allowed}
      <button
        class="row__grip"
        type="button"
        tabindex="-1"
        aria-label={words.reorderHint}
        title={words.reorderHint}
        onpointerdown={(event) => grab(event, item, index)}
        onpointermove={dragged}
        onpointerup={dropped}
        onpointercancel={() => (drag = null)}
        onlostpointercapture={() => (drag = null)}
      >
        <Icon name="grip" size={18} />
      </button>
    {:else}
      <span class="row__mark"></span>
    {/if}
  </li>
  {#if attaching?.id === item.id}
    <li class="attach">
      <form
        class="attach__form"
        onsubmit={(event) => {
          event.preventDefault();
          void attach(item);
        }}
      >
        <!-- svelte-ignore a11y_autofocus -->
        <input
          class="field corner attach__field"
          type="text"
          spellcheck="false"
          autocomplete="off"
          autofocus
          aria-label={words.linkField(myService)}
          placeholder={words.linkField(myService)}
          bind:value={attaching.text}
        />
        <button class="button button--line corner" type="submit">{words.useLink}</button>
        <button
          class="icon-button corner"
          type="button"
          aria-label={words.cancel}
          title={words.cancel}
          onclick={() => (attaching = null)}
        >
          <Icon name="x" size={18} />
        </button>
      </form>
      {#if attaching.notice !== null}
        <p class="note attach__notice" role="status">{attaching.notice}</p>
      {/if}
    </li>
  {/if}
{/snippet}

<section class="queue" aria-labelledby="queue-title">
  <header class="queue__head">
    <h2 id="queue-title" class="queue__title">{words.queue}</h2>
    <button
      id="queue-add"
      class="icon-button corner"
      type="button"
      aria-label={words.addTracks}
      aria-disabled={!allowed}
      title={queueReason ?? words.addTracks}
      onclick={() => {
        if (allowed) onadd();
      }}
    >
      <Icon name="plus" />
    </button>
  </header>

  {#if current === null && upcoming.length === 0}
    <div class="queue__empty">
      <p>{words.queueEmpty}</p>
      {#if allowed}
        <button class="button button--solid corner" type="button" onclick={onadd}>
          {words.addTracks}
        </button>
      {/if}
    </div>
  {:else}
    <ol
      class="queue__rows"
      class:queue__rows--dragging={drag !== null}
      class:queue__rows--settling={settling}
      bind:this={list}
    >
      {#if current !== null}
        <!-- Its own row for each track, so the row of the track before can leave as itself. -->
        {#key current.id}
          {@render row(current, -1)}
        {/key}
      {/if}
      {#each upcoming as item, index (item.id)}
        {@render row(item, index)}
      {/each}
    </ol>
  {/if}

  <footer class="queue__foot">
    {#if clearing && allowed}
      <span class="queue__sum">{words.clearQuestion}</span>
      <span class="queue__tools">
        <button class="button button--quiet corner queue__word" type="button" onclick={clear}>
          {words.clearQueue}
        </button>
        <button
          class="button button--quiet corner queue__word"
          type="button"
          onclick={() => (clearing = false)}
        >
          {words.cancel}
        </button>
      </span>
    {:else}
      <span class="queue__sum">
        {#if upcoming.length > 0}
          {words.summary(upcoming.length, minutes(view.queue.upcoming_ms))}
        {/if}
      </span>
      {#if allowed}
        <span class="queue__tools">
          {#if upcoming.length > 0}
            <button
              class="button button--quiet corner queue__word"
              type="button"
              onclick={() => (clearing = true)}
            >
              {words.clearQueue}
            </button>
          {/if}
          <button
            class="icon-button corner"
            type="button"
            aria-label={words.shuffle}
            aria-disabled={upcoming.length < 2}
            title={words.shuffle}
            onclick={() => {
              if (upcoming.length >= 2) void ask({ do: "shuffle" });
            }}
          >
            <Icon name="shuffle" size={18} />
          </button>
          <button
            class="icon-button corner queue__repeat"
            type="button"
            aria-label={words.repeats[view.queue.repeat]}
            aria-pressed={view.queue.repeat !== "off"}
            title={words.repeats[view.queue.repeat]}
            onclick={() => void ask({ do: "repeat", mode: nextRepeat[view.queue.repeat] })}
          >
            <Icon name={view.queue.repeat === "track" ? "repeat-one" : "repeat"} size={18} />
          </button>
        </span>
      {:else}
        <span class="note queue__locked">{queueReason}</span>
      {/if}
    {/if}
  </footer>
  <p id="queue-keys" class="sr">{words.rowKeys}</p>
  <p class="sr" aria-live="polite">{said}</p>
</section>

<style>
  .queue {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
  }

  .queue__head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 40px;
    padding: 0 var(--s1) 0 var(--s2);
  }

  .queue__title {
    font: var(--text-heading);
  }

  .queue__rows {
    /* Positioned: rows measure their place in it, and a leaving row's copy is placed in it. */
    position: relative;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--rule) transparent;
    padding-bottom: var(--s2);
  }

  .queue__rows--dragging {
    cursor: grabbing;
  }

  .queue__empty {
    display: grid;
    align-content: center;
    justify-items: center;
    gap: var(--s4);
    color: var(--fg-soft);
  }

  .row {
    --r: var(--r-row);
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 56px;
    padding: 0 var(--s2);
    /* Rows make room for a dragged one on the shared curve. A move of the list itself is
       played by lib/reflow.ts, which leaves this transition out of its way. */
    transition:
      background-color var(--t-press) var(--ease),
      transform var(--t-move) var(--ease);
  }

  /* The frame a drop lands in: nothing transitions, the reflow takes it from there. */
  .queue__rows--settling .row {
    transition: none;
  }

  .row:hover,
  .row:focus-within {
    background: var(--wash);
  }

  /* The track that plays: one faint tint, and a mark where the others have their handle. */
  .row--current,
  .row--current:hover {
    background: var(--wash-strong);
  }

  /* The row in the hand: lifted by a shadow above the others, not scaled, and drawn without a
     transition so it stays under the pointer. Its neighbours show where it would land. */
  .row--dragged,
  .row--dragged:hover {
    z-index: 2;
    background: var(--panel);
    backdrop-filter: var(--panel-blur);
    box-shadow: 0 6px 18px var(--shadow);
    transition:
      background-color var(--t-press) var(--ease),
      box-shadow var(--t-state) var(--ease);
  }

  .row__main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--s3);
    height: 100%;
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
  }

  .row__main:focus-visible {
    outline-offset: -2px;
    border-radius: var(--r-row);
  }

  .row__text {
    min-width: 0;
    display: grid;
  }

  .row__title,
  .row__by {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row__title {
    font: var(--text-strong);
    font-weight: 500;
  }

  .row__by {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  /* The playing row sits on a tint over the cover: its second line takes the full text color,
     since the soft one fell to 4.4:1 on bright art. */
  .row--current .row__by {
    color: var(--fg);
  }

  .row--troubled .row__title {
    color: var(--fg-soft);
  }

  /* What can be done with a row shows while it is pointed at or holds the focus. The space
     is there all along, so nothing in the row moves. */
  .row__actions {
    display: flex;
    align-items: center;
    opacity: 0;
    transition: opacity var(--t-state) var(--ease);
  }

  .row:hover .row__actions,
  .row:focus-within .row__actions {
    opacity: 1;
  }

  .row__word {
    height: 28px;
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg);
  }

  .row__time {
    width: 40px;
    font: var(--text-meta);
    font-variant-numeric: tabular-nums;
    color: var(--fg-soft);
    text-align: right;
  }

  .row__adder {
    display: grid;
    width: 18px;
  }

  .row__grip,
  .row__mark {
    flex: none;
    display: grid;
    place-items: center;
    width: 24px;
    height: 32px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg-soft);
  }

  .row__grip {
    cursor: grab;
    touch-action: none;
  }

  .row__grip:hover {
    color: var(--fg);
  }

  .row--current .row__mark {
    color: var(--fg);
  }

  .attach {
    display: grid;
    gap: var(--s1);
    padding: var(--s1) var(--s2) var(--s2) calc(40px + var(--s2) + var(--s3));
  }

  .attach__form {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .attach__field {
    height: 36px;
  }

  .attach__notice {
    user-select: text;
    -webkit-user-select: text;
  }

  .queue__foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 40px;
    padding: 0 var(--s1) 0 var(--s2);
  }

  .queue__sum {
    font: var(--text-meta);
    font-variant-numeric: tabular-nums;
    color: var(--fg-soft);
  }

  .queue__locked {
    font: var(--text-meta);
    color: var(--fg-soft);
    text-align: right;
  }

  .queue__tools {
    display: flex;
    align-items: center;
  }

  .queue__word {
    font: var(--text-meta);
  }

  /* Repeat is on: the icon takes the full text color and a dot under it. */
  .queue__repeat[aria-pressed="true"] {
    position: relative;
    color: var(--fg);
  }

  .queue__repeat[aria-pressed="true"]::after {
    content: "";
    position: absolute;
    bottom: 2px;
    width: 3px;
    height: 3px;
    border-radius: 50%;
    background: currentColor;
  }

  @media (forced-colors: active) {
    .row--current {
      outline: 1px solid Highlight;
      outline-offset: -1px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .row,
    .row__actions {
      transition: none;
    }
  }
</style>
