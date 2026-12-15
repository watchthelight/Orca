<!-- <wtl> project: orca | file: apps/desktop/src/pod/Queue.svelte | author: watchthelight </wtl> -->
<!-- The Pod queue: the track that plays, then what comes after it, in order. Both people work
     on the same list. What it shows is the host's list as last reported. A row that was just
     dragged is shown in its new place until the host has answered. -->
<script lang="ts">
  import { body } from "../lib/enter";
  import { tick, untrack } from "svelte";
  import { landing, makeRoom } from "../lib/drag";
  import { WAIT_MS } from "../lib/motion";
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
    type Command,
    type Item,
    type Place,
    type PodView,
    type Refusal,
    type RepeatMode,
  } from "../lib/pod";
  import {
    movesToSay,
    neighbourOf,
    newsOf,
    replay,
    shown,
    type Held,
    type Intent,
    type Unsaid,
  } from "../lib/queue";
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

  /** How near an edge of the list the pointer carries the list along, in pixels. */
  const EDGE = 36;
  /** The fastest the list moves along under a carried row, in pixels a second. */
  const EDGE_SPEED = 720;
  /** How long an answered change is kept when the host's list never shows it, in milliseconds. */
  const SETTLE_MS = 1500;
  /** How long a row that somebody else added or moved stays marked, in milliseconds. */
  const FRESH_MS = 1400;

  let list = $state<HTMLElement | null>(null);
  /**
   * A row in the hand, by its id: the gap it is over, counted in rows, how far it is drawn
   * from its place in pixels, where in the row the pointer took it, its height, which is the
   * room its neighbours make for it, and where the pointer is now.
   */
  let drag = $state<{
    id: string;
    to: number;
    dy: number;
    grip: number;
    height: number;
    y: number;
  } | null>(null);
  /** For the one frame in which a drop lands, the rows take their places without a transition. */
  let settling = $state(false);
  const reflow = new Reflow(() => list);
  /** What this side asked for and the host has not shown yet (lib/queue.ts). */
  let intents = $state<Intent[]>([]);
  let asked = 0;
  let clearing = $state(false);
  /** The row a link is being pasted for, and what has been typed. */
  let attaching = $state<{ id: string; text: string; notice: string | null } | null>(null);
  let said = $state("");
  /** Rows that somebody else just added or moved. */
  let fresh = $state<ReadonlySet<string>>(new Set());
  /** A shuffle this side asked for is on its way, so its result is not announced as news. */

  /** Why the queue cannot be changed from here, or null. */
  const queueReason = $derived(queueOff(view));
  const allowed = $derived(queueReason === null);
  const current = $derived(view.queue.current);
  // The host's list with this side's unanswered changes on top, each by the id of its row.
  const upcoming = $derived(replay(view.queue.upcoming, intents));
  /** Rows with a change the host has not answered. */
  const waiting = $derived(
    new Set(intents.filter((intent) => !intent.answered).map((intent) => intent.item)),
  );
  /** The changes that have waited longer than a moment, by their keys. The moment is counted
   *  here and not as a delay in the stylesheet: a row that is moved in the page starts its
   *  styles afresh, and a delay would be skipped. */
  let late = $state<ReadonlySet<number>>(new Set());
  /** Rows that show they are waiting. */
  const slow = $derived(
    new Set(
      intents
        .filter((intent) => !intent.answered && late.has(intent.key))
        .map((intent) => intent.item),
    ),
  );
  const dragging = $derived(drag !== null);
  /** Where the carried row stands in the list right now, whatever was added or removed above. */
  const dragFrom = $derived.by(() => {
    const id = drag?.id;
    return id === undefined ? -1 : upcoming.findIndex((row) => row.id === id);
  });

  // Every change of order, from here, from the other side or from the host's answer, moves the
  // rows to their places: where they were drawn is noted before the list changes, and the
  // movement starts from there after it (lib/reflow.ts). What held the keyboard focus keeps it.
  const shownIds = $derived([current?.id ?? "", ...upcoming.map((row) => row.id)]);
  const order = $derived(shownIds.join(" "));
  let held: { element: HTMLElement; row: string | null; ids: string[] } | null = null;
  $effect.pre(() => {
    void order;
    untrack(() => {
      reflow.measure();
      const active = document.activeElement;
      held =
        list !== null && active instanceof HTMLElement && list.contains(active)
          ? {
              element: active,
              row: active.closest<HTMLElement>("[data-id]")?.dataset.id ?? null,
              ids: Array.from(list.querySelectorAll<HTMLElement>("[data-id]"), (row) => row.dataset.id ?? ""),
            }
          : null;
    });
  });
  $effect(() => {
    void order;
    untrack(() => {
      const carried = drag;
      if (carried !== null && dragFrom < 0) {
        // The row in the hand is gone: somebody removed it, or its turn to play came.
        said = words.refusal({ kind: "no_item" });
        release();
      } else if (carried !== null) {
        // The list changed under a carried row. The row stays under the pointer, and the
        // others travel to where they now make room for it.
        carry(carried.y);
        void tick().then(() => reflow.play(carried.id));
      } else {
        reflow.play();
      }
      keepFocus();
    });
  });

  // A lock that comes while a row is carried ends the carrying. The footer says why.
  $effect(() => {
    if (allowed) return;
    untrack(() => {
      if (drag === null) return;
      said = queueReason ?? "";
      drag = null;
    });
  });

  // While a row is carried: the list moves along when the pointer rests near an edge, and
  // Escape puts the row back, wherever the keyboard focus is.
  $effect(() => {
    if (!dragging) return;
    let frame = 0;
    let last = performance.now();
    // Where the list stands is read once for the carrying and again only when it can have
    // changed. Read on every frame, it made the browser lay the page out on every frame,
    // between the row's move and its drawing, and the row trailed the pointer.
    listBox = null;
    const stale = (): void => {
      listBox = null;
    };
    const watch = new ResizeObserver(stale);
    if (list !== null) watch.observe(list);
    window.addEventListener("resize", stale);
    const step = (now: number): void => {
      const carried = untrack(() => drag);
      if (carried !== null && list !== null) {
        const box = boxOfList(list);
        const into = Math.max(box.top + EDGE - carried.y, carried.y - (box.bottom - EDGE));
        if (into > 0) {
          const way = carried.y < box.top + EDGE ? -1 : 1;
          const before = list.scrollTop;
          list.scrollTop += (way * EDGE_SPEED * Math.min(1, into / EDGE) * Math.min(now - last, 50)) / 1000;
          if (list.scrollTop !== before) carry(carried.y);
        }
      }
      last = now;
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    const escape = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      said = words.moveCancelled;
      drag = null;
    };
    window.addEventListener("keydown", escape, true);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("keydown", escape, true);
      window.removeEventListener("resize", stale);
      watch.disconnect();
      listBox = null;
    };
  });

  /** Where the list stands in the window while a row is carried, read once (see above). */
  let listBox: DOMRect | null = null;
  function boxOfList(of: HTMLElement): DOMRect {
    listBox ??= of.getBoundingClientRect();
    return listBox;
  }

  // What the other listeners did to the queue is said for a screen reader, and the row they
  // added or moved is marked for a moment. It is read from queues the host described and from
  // no others. The engine of a guest draws what this side asked for into the view before the
  // host has answered (`unanswered`), and such a view says what was asked for, not what the
  // Pod holds: read as news it turned a refused change of this side into something the others
  // did. The host's list names who added a row. It does not say who moved or removed one, so
  // that is not claimed.
  function heldOf(queue: PodView["queue"]): Held {
    const known = new Set(queue.history.map((item) => item.id));
    if (queue.current !== null) known.add(queue.current.id);
    for (const item of queue.upcoming) known.add(item.id);
    return { upcoming: queue.upcoming.map((item) => item.id), known };
  }

  /** The last queue of the host that was read, or null before the first. */
  let hostHeld: Held | null = untrack(() => (view.queue.unanswered > 0 ? null : heldOf(view.queue)));
  let hostRows: readonly Item[] = untrack(() => view.queue.upcoming);
  /** This side's own clear and shuffle that the host's list has not shown yet, by their keys. */
  const wholes = { clear: new Set<number>(), shuffle: new Set<number>() };
  /** This side's moves that have not been said yet. */
  let unsaid: Unsaid[] = [];
  let freshTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const queue = view.queue;
    const pending = intents;
    untrack(() => {
      // Ahead of the host: nothing in this view says what the host agreed to.
      if (queue.unanswered > 0) return;
      const lines = news(queue, pending);
      // An answered change has nothing left to say once the host's list shows it. This comes
      // after the news, which has to know that the change was this side's own.
      const ids = queue.upcoming.map((row) => row.id);
      const kept = pending.filter((intent) => !(intent.answered && shown(ids, intent)));
      if (kept.length !== pending.length) intents = kept;
      lines.push(...movesSaid(queue.upcoming, kept));
      if (lines.length > 0) said = lines.join(". ");
    });
  });
  $effect(() => () => clearTimeout(freshTimer));

  /** Takes one mark of an own clear or shuffle, if there is one. */
  function take(marks: Set<number>): boolean {
    const [first] = marks;
    if (first === undefined) return false;
    marks.delete(first);
    return true;
  }

  /** What the others did between the last queue of the host and this one, as lines to say. */
  function news(queue: PodView["queue"], pending: readonly Intent[]): string[] {
    const rows = queue.upcoming;
    const before = hostHeld;
    const beforeRows = hostRows;
    if (before !== null && beforeRows === rows) return [];
    const after = heldOf(queue);
    hostHeld = after;
    hostRows = rows;
    if (before === null) return [];
    const own = new Set(pending.map((intent) => intent.item));
    const change = newsOf(before, after, own);
    const byId = new Map(rows.map((row) => [row.id, row]));
    const touched: string[] = [];
    const lines: string[] = [];
    const theirsAdded = change.added.flatMap((id) => {
      const row = byId.get(id);
      return row !== undefined && row.added_by !== view.you ? [row] : [];
    });
    const first = theirsAdded[0];
    if (first !== undefined) {
      const adder = seat(view, first.added_by)?.name ?? "";
      const same = theirsAdded.every((row) => row.added_by === first.added_by);
      if (adder !== "" && same) {
        lines.push(
          theirsAdded.length === 1
            ? words.addedByOther(adder, first.track.title)
            : words.addedManyByOther(adder, theirsAdded.length),
        );
      }
      touched.push(...theirsAdded.map((row) => row.id));
    }
    const gone = change.removed;
    if (gone.length > 0 && rows.length === 0 && take(wholes.clear)) {
      // This side cleared the queue, and the host's queue is empty.
      lines.push(words.cleared);
    } else if (gone.length === 1) {
      const title = beforeRows.find((row) => row.id === gone[0])?.track.title;
      if (title !== undefined) lines.push(words.removedFromQueue(title));
    } else if (gone.length > 1) {
      lines.push(words.removedMany(gone.length));
    }
    if (change.moved !== null) {
      const row = byId.get(change.moved);
      const at = rows.findIndex((other) => other.id === change.moved);
      if (row !== undefined) {
        lines.push(words.moved(row.track.title, at + 1));
        touched.push(row.id);
      }
    }
    // Two neighbours that changed places: the orders do not say which of them was carried, so
    // both are named and neither is called the one that moved.
    if (change.swapped !== null) {
      const upper = byId.get(change.swapped[0]);
      const lower = byId.get(change.swapped[1]);
      if (upper !== undefined && lower !== undefined) {
        lines.push(words.swapped(upper.track.title, lower.track.title));
        touched.push(upper.id, lower.id);
      }
    }
    // An order that no single row explains: a shuffle, or several moves that came in one
    // view. The list does not say which, so it is not called a shuffle. This side's own
    // shuffle needs no telling.
    if (change.reordered && !take(wholes.shuffle)) lines.push(words.reordered);
    if (touched.length > 0) {
      fresh = new Set(touched);
      clearTimeout(freshTimer);
      freshTimer = setTimeout(() => (fresh = new Set()), FRESH_MS);
    }
    return lines;
  }

  /**
   * The moves of this side that are settled, as lines to say: once per row, when nothing of
   * this side is unanswered for it any more, and with the place the host's list gives it. The
   * list drawn here is not asked, because it also holds moves the host may still refuse.
   */
  function movesSaid(rows: readonly Item[], pending: readonly Intent[]): string[] {
    const settled = movesToSay(
      unsaid,
      pending,
      rows.map((row) => row.id),
    );
    unsaid = settled.keep;
    return settled.say.flatMap(({ at }) => {
      const row = rows[at];
      return row === undefined ? [] : [words.moved(row.track.title, at + 1)];
    });
  }

  const myService = $derived(words.services[view.player.provider]);
  const nextRepeat: Record<RepeatMode, RepeatMode> = { off: "queue", queue: "track", track: "off" };

  function person(id: ParticipantId): { name: string; hue: number; picture: string | null } | null {
    const who = seat(view, id);
    return who === null
      ? null
      : { name: who.name, hue: who.avatar.hue, picture: pictureOf(view, id) };
  }

  async function ask(command: Command): Promise<boolean> {
    const refusal = await link.send(command);
    if (refusal !== null) onrefused(refusal);
    return refusal === null;
  }

  /**
   * Asks the host for a change to one row and shows it as asked for until the answer. A
   * refusal takes it back at once. An answered change stays until the host's list shows it.
   */
  async function intend(
    change: { kind: "move"; item: string; place: Place } | { kind: "remove"; item: string },
  ): Promise<boolean> {
    const key = ++asked;
    if (change.kind === "move" && !unsaid.some((row) => row.item === change.item)) {
      unsaid = [...unsaid, { item: change.item, accepted: false }];
    }
    intents = [...intents, { ...change, key, answered: false }];
    const command: Command =
      change.kind === "move"
        ? { do: "move", item: change.item, place: change.place }
        : { do: "remove", item: change.item };
    const timer = setTimeout(() => (late = new Set([...late, key])), WAIT_MS);
    const accepted = await ask(command);
    clearTimeout(timer);
    if (late.has(key)) late = new Set([...late].filter((other) => other !== key));
    if (!accepted) {
      intents = intents.filter((intent) => intent.key !== key);
      return false;
    }
    // Noted before the list of intents changes: what runs on that change says the move.
    if (change.kind === "move") {
      unsaid = unsaid.map((row) => (row.item === change.item ? { ...row, accepted: true } : row));
    }
    intents = intents.map((intent) => (intent.key === key ? { ...intent, answered: true } : intent));
    setTimeout(() => {
      intents = intents.filter((intent) => intent.key !== key);
    }, SETTLE_MS);
    return true;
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

  /** A place among the other rows, named by its neighbours and never by a number. */
  function placeAt(id: string, index: number): Place {
    const others = upcoming.filter((row) => row.id !== id);
    const before = others[index];
    const after = others[index - 1];
    if (after === undefined) return { at: "next" };
    if (before === undefined) return { at: "end" };
    return { at: "between", after: after.id, before: before.id };
  }

  /** Moves a row. It is said as moved once the host has agreed, with the place it then has. */
  async function moveTo(item: Item, index: number): Promise<void> {
    await intend({ kind: "move", item: item.id, place: placeAt(item.id, index) });
  }

  function rowOf(id: string): HTMLElement | null {
    return list?.querySelector<HTMLElement>(`[data-upcoming][data-id="${CSS.escape(id)}"]`) ?? null;
  }

  function grab(event: PointerEvent, item: Item): void {
    if (!allowed || event.button !== 0) return;
    event.preventDefault();
    // The handle keeps the pointer for the length of the drag. When the system takes it away,
    // because another window came to the front, say, the drag is over and nothing is moved.
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    const row = handle.closest<HTMLElement>("[data-upcoming]");
    if (row === null) return;
    // A row taken while it still travels is taken where it is drawn.
    const box = row.getBoundingClientRect();
    for (const animation of row.getAnimations()) animation.cancel();
    drag = {
      id: item.id,
      to: upcoming.findIndex((other) => other.id === item.id),
      dy: 0,
      grip: event.clientY - box.top,
      height: row.offsetHeight,
      y: event.clientY,
    };
    carry(event.clientY);
  }

  /**
   * Puts the carried row under the pointer at `y` and finds the gap it is over. Both are read
   * from where the rows lie in the layout, not where they are drawn while they make room, so
   * neither flickers as they move, and neither is thrown off when the list scrolls or
   * somebody else's change moves the rows.
   */
  function carry(y: number): void {
    if (drag === null || list === null) return;
    const row = rowOf(drag.id);
    if (row === null) return;
    const frame = dragging ? boxOfList(list) : list.getBoundingClientRect();
    const rows = Array.from(list.querySelectorAll<HTMLElement>("[data-upcoming]"));
    const at = y - frame.top + list.scrollTop;
    let to = rows.length;
    for (const [index, other] of rows.entries()) {
      if (at < other.offsetTop + other.offsetHeight / 2) {
        to = index;
        break;
      }
    }
    const dy = y - drag.grip - (frame.top - list.scrollTop + row.offsetTop);
    drag = { ...drag, to, dy, y };
  }

  /** Lets go of the carried row without moving it, and plays everything back to its place. */
  function release(): void {
    settling = true;
    drag = null;
    void tick().then(() => {
      reflow.play();
      requestAnimationFrame(() => (settling = false));
    });
  }

  /**
   * The row is let go. Where everything is drawn is noted first; then the rows take their new
   * places in one step and travel there from where they were: the dropped row from under the
   * pointer, its neighbours from the room they made, which is where they now belong.
   */
  function dropped(): void {
    if (drag === null) return;
    const { id, to } = drag;
    const from = dragFrom;
    reflow.measure();
    const item = upcoming[from];
    const index = landing(from, to);
    release();
    if (item !== undefined && item.id === id && index !== from) void moveTo(item, index);
  }

  /** Where a row is drawn during a drag: carried, making room, or where it is. */
  function shift(id: string, index: number): string | undefined {
    if (drag === null || dragFrom < 0) return undefined;
    if (id === drag.id) return `translateY(${drag.dy}px)`;
    const room = makeRoom(index, dragFrom, drag.to, drag.height);
    return room === 0 ? undefined : `translateY(${room}px)`;
  }

  async function refocus(id: string): Promise<void> {
    await tick();
    list
      ?.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"] .row__main`)
      ?.focus({ preventScroll: true });
  }

  /**
   * After the list changed: what held the keyboard focus holds it again. A row that is moved
   * in the page loses the focus by that alone. A row that left hands it to its neighbour, so
   * the keyboard keeps its place whoever removed the row.
   */
  function keepFocus(): void {
    const was = held;
    held = null;
    if (was === null) return;
    const active = document.activeElement;
    if (active !== null && active !== document.body) return;
    if (was.element.isConnected) {
      was.element.focus({ preventScroll: true });
      return;
    }
    const next = was.row === null ? null : neighbourOf(was.ids, was.ids.indexOf(was.row));
    const main =
      next === null
        ? null
        : (list?.querySelector<HTMLElement>(`[data-id="${CSS.escape(next)}"] .row__main`) ?? null);
    if (main !== null) main.focus({ preventScroll: true });
    else document.getElementById("queue-add")?.focus({ preventScroll: true });
  }

  function keyed(event: KeyboardEvent, item: Item, index: number): void {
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
      void refocus(item.id);
      void moveTo(item, to);
    } else if (event.key === "Delete") {
      event.preventDefault();
      void intend({ kind: "remove", item: item.id });
    }
  }

  function jump(item: Item): void {
    if (current?.id === item.id || jumpOff(view) !== null) return;
    void ask({ do: "jump", item: item.id });
  }

  /**
   * Asks for a change to the whole list and notes it as this side's own until the host's list
   * shows it. A refusal takes the note back. The answer and the new list come close together,
   * in either order, so an agreed change keeps its note for a moment.
   */
  async function whole(kind: "clear" | "shuffle"): Promise<void> {
    const key = ++asked;
    wholes[kind].add(key);
    const accepted = await ask({ do: kind });
    if (accepted) setTimeout(() => wholes[kind].delete(key), SETTLE_MS);
    else wholes[kind].delete(key);
  }

  async function clear(): Promise<void> {
    clearing = false;
    if (!allowed) return;
    await whole("clear");
  }

  async function shuffle(): Promise<void> {
    if (upcoming.length < 2) return;
    await whole("shuffle");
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
      attaching = { id: item.id, text, notice: words.findFailure(findFailure(error), myService) };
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
    class:row--waiting={slow.has(item.id)}
    class:row--fresh={fresh.has(item.id)}
    aria-busy={waiting.has(item.id) ? "true" : undefined}
    title={waiting.has(item.id) ? words.waitingForHost : undefined}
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
        {#if item.note}
          <span class="row__note" title={item.note}>{words.note.inQueue(item.note)}</span>
        {/if}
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
            aria-label={words.moveToTopOf(item.track.title)}
            title={words.moveToTop}
            onclick={() => {
              void refocus(item.id);
              void moveTo(item, 0);
            }}
          >
            <Icon name="top" size={18} />
          </button>
        {/if}
        <button
          class="icon-button corner"
          type="button"
          aria-label={words.removeOf(item.track.title)}
          title={words.remove}
          onclick={() => void intend({ kind: "remove", item: item.id })}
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
        onpointerdown={(event) => grab(event, item)}
        onpointermove={(event) => carry(event.clientY)}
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
    <!-- The last track is over, or the queue was cleared: the words come in one fade, and the
         button under them can be pressed from the first frame. -->
    <div class="queue__empty" in:body>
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
    <span class="queue__sum">
      {#if clearing && allowed}
        {words.clearQuestion}
      {:else if upcoming.length > 0}
        {words.summary(upcoming.length, minutes(view.queue.upcoming_ms))}
      {/if}
    </span>
    {#if allowed}
      <span class="queue__tools">
        {#if clearing}
          <button class="button button--quiet corner queue__word" type="button" onclick={clear}>
            {words.clearQueue}
          </button>
        {/if}
        {#if upcoming.length > 0 || clearing}
          <!-- One button in one place for both words: what stands under the pointer after
               "Clear queue" was pressed is "Cancel", so a second press in the same place, or a
               double click, clears nothing. The queue is cleared by the button beside it. -->
          <button
            class="button button--quiet corner queue__word queue__swap"
            type="button"
            onclick={() => (clearing = !clearing)}
          >
            <span data-shown={!clearing}>{words.clearQueue}</span>
            <span data-shown={clearing}>{words.cancel}</span>
          </button>
        {/if}
        <button
          class="icon-button corner"
          type="button"
          aria-label={words.shuffle}
          aria-disabled={upcoming.length < 2}
          title={words.shuffle}
          onclick={() => void shuffle()}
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

  /* The ring of a focused row is the row's own, so it has the row's size and its corner. The
     button inside covers the cover and the text only: a ring around that ended before the
     time and the handle, and had a plain round corner inside the row's continuous one. */
  .row__main:focus-visible {
    outline: none;
  }

  .row:has(> .row__main:focus-visible) {
    outline: 2px solid var(--fg);
    outline-offset: -2px;
  }

  .row__text {
    min-width: 0;
    display: grid;
  }

  .row__title,
  .row__by,
  .row__note {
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

  /* A dedication from whoever added the track (Orca 2.1). */
  .row__note {
    font: var(--text-meta);
    font-style: italic;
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

  /* A change the host has not answered for longer than a moment: the row steps back. */
  .row > :not(.row__actions) {
    transition: opacity var(--t-state) var(--ease);
  }

  .row--waiting > :not(.row__actions) {
    opacity: 0.5;
  }

  /* A row somebody else just added or moved, so the eye finds what changed. */
  .row--fresh {
    background: var(--wash);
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

  /* On the tint of the row that plays the soft foreground would fall under 4.5 to 1 on a
     deep sky: its time is in the strong one (lib/sky.test.ts). */
  .row--current .row__time {
    color: var(--fg);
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
    position: relative;
    cursor: grab;
    touch-action: none;
  }

  /* The grip is drawn 24 by 32 and takes a press on 40 by 56: the whole height of its row and
     the gaps on both sides of it, which belong to nothing else. */
  .row__grip::after {
    content: "";
    position: absolute;
    inset: -12px calc(-1 * var(--s2));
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

  /* Both words in one place, the button as wide as the wider: it does not move or change
     size when the word changes, and the pointer that pressed one is on the other. */
  .queue__swap {
    display: inline-grid;
    justify-items: center;
  }

  .queue__swap > span {
    grid-area: 1 / 1;
  }

  .queue__swap > span[data-shown="false"] {
    visibility: hidden;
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

    .row > :not(.row__actions) {
      transition: none;
    }
  }
</style>
