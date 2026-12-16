<!-- <wtl> project: orca | file: apps/desktop/src/screens/Pod.svelte | author: watchthelight </wtl> -->
<!-- A Pod, from the first moment to the last. Which face shows follows the Pod itself: the
     invitation while the host waits, a line and a way out while a guest is on the way in or
     after the Pod is over, and otherwise the player: the two people, the track that plays
     with its cover, the queue beside it, and playback along the lower edge. The compact
     player is the same Pod in a small window, for as long as the listener wants it so. -->
<script lang="ts">
  import Surface from "../ui/Surface.svelte";
  import { tick, untrack } from "svelte";
  import type { ArtSource } from "../lib/art";
  import type { CompactPlayer } from "../lib/compact.svelte";
  import { reducedMotion, SPRING_SMOOTH, springDuration, springEasing } from "../lib/motion";
  import { screen as panelMotion } from "../lib/enter";
  import { recapOf } from "../lib/recap";
  import { panelFor, people, pictureOf, reactionsOn, type PodView, type Presets, type Reach, type Refusal, type Telemetry } from "../lib/pod";
  import { asks, type WhoIsThere } from "../lib/whohas";
  import { queueHidden, storeQueueHidden } from "../lib/profile";
  import type { PodLink } from "../lib/session.svelte";
  import { queueOff, refusalWords } from "../lib/standing";
  import AddTracks from "../pod/AddTracks.svelte";
  import Compact from "../pod/Compact.svelte";
  import Controls from "../pod/Controls.svelte";
  import People from "../pod/People.svelte";
  import Queue from "../pod/Queue.svelte";
  import Stage from "../pod/Stage.svelte";
  import SyncPanel from "../pod/SyncPanel.svelte";
  import WebControl from "../pod/WebControl.svelte";
  import { pod as words } from "../strings/pod";
  import Invite from "./Invite.svelte";
  import Chat from "../pod/Chat.svelte";
  import Standby from "./Standby.svelte";

  let {
    view,
    viewAt,
    telemetry,
    reach,
    presets,
    art,
    link,
    compact,
    face = $bindable(),
    panel = $bindable("queue"),
    onleave,
    onjoin,
    onopenplayer,
  }: {
    view: PodView;
    /** The page's clock when `view` arrived. */
    viewAt: number;
    telemetry: Telemetry | null;
    reach: Reach | null;
    presets: Presets | null;
    art: ArtSource;
    link: PodLink;
    /** The window as the compact player. */
    compact: CompactPlayer;
    /** What the host looks at: the invitation, or the player. */
    face: "invite" | "player";
    /** What stands beside the track: the queue, the search for tracks, or the sync panel. */
    panel?: "queue" | "add" | "sync" | "control" | "chat";
    /** Leaves or ends the Pod and goes back to the start. */
    onleave: () => void;
    /** Goes back to the code field after a try to join that failed. */
    onjoin: () => void;
    /** Starts the music player. Missing where that cannot be done. */
    onopenplayer?: (() => void) | undefined;
  } = $props();

  // The Pod as it last stood while open, for the card at its end (lib/recap.ts): the end's own
  // view may no longer hold the queue.
  let lastOpen = $state<PodView | null>(null);
  $effect(() => {
    if (view.stage === "open") lastOpen = view;
  });
  const recap = $derived(view.stage === "over" && lastOpen !== null ? recapOf(lastOpen) : null);

  /** How long a line about something that did not work stays. */
  const NOTICE_MS = 6000;

  let queueShown = $state(!queueHidden());
  let notice = $state<string | null>(null);
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;

  const hosting = $derived(view.role === "host");
  /** Who can be asked whether their service has a track, for the rows of Add tracks (2.5). */
  const whoIsThere = $derived<WhoIsThere | null>(
    asks(view)
      ? { people: people(view), you: view.you, answers: view.who_has ?? null, picture: (of) => pictureOf(view, of) }
      : null,
  );
  const beside = $derived(queueShown || panel !== "queue");

  /** The newest chat line seen with the chat open; what came after it is new (2.1). */
  let chatSeen = $state(0);
  const chatUnread = $derived(
    panel === "chat" ? 0 : (view.chat ?? []).filter((line) => line.n > chatSeen && line.who !== view.you).length,
  );
  $effect(() => {
    const newest = view.chat?.at(-1)?.n ?? 0;
    if (panel === "chat") chatSeen = newest;
  });

  // The host's face follows what happens: somebody asks to come in, and the question is
  // shown. The friend is in, and the player is.
  let hadGuests = untrack(() => view.guests.length);
  let wasAsked = untrack(() => view.asking !== null);
  $effect(() => {
    const has = view.guests.length;
    const asked = view.asking !== null;
    if (view.role === "host") {
      if (has > hadGuests) face = "player";
      if (asked && !wasAsked) face = "invite";
    }
    hadGuests = has;
    wasAsked = asked;
  });

  // Somebody who may no longer change the queue has no search to look at (lib/pod.ts).
  $effect(() => {
    const may = panelFor(panel, view);
    if (may !== panel) panel = may;
  });

  function say(text: string): void {
    notice = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice = null), NOTICE_MS);
  }

  // How an offer of the Pod came out is said once: a no or no answer leaves the host the
  // host and tells them, and a yes tells everyone who hosts now (2.5.5).
  let offerSeen = untrack(() => view.offer_past?.n ?? 0);
  $effect(() => {
    const past = view.offer_past ?? null;
    if (past === null || past.n === offerSeen) return;
    offerSeen = past.n;
    const text = words.offerPast(past, view.role === "host");
    if (text !== null) untrack(() => say(text));
  });

  async function closeAdd(): Promise<void> {
    panel = "queue";
    await tick();
    document.getElementById("queue-add")?.focus();
  }

  /** What is written in the chat and not sent. It outlives the chat panel and goes with the
   *  Pod: this screen is the Pod's. */
  let chatDraft = $state("");

  /**
   * Closes a panel from inside it, by its back button or Escape, and gives the keyboard focus
   * back to the control that opens it (pod/Controls.svelte), by its id: the panel's own
   * buttons leave the page with it, and focus would fall to the document.
   */
  async function closePanel(opener: string): Promise<void> {
    panel = "queue";
    await tick();
    const within = document.activeElement;
    // Somebody who already went elsewhere stays there.
    if (within !== null && within !== document.body && within.isConnected && within.closest(".pod__panel") === null) return;
    document.getElementById(opener)?.focus({ preventScroll: true });
  }

  function refused(refusal: Refusal): void {
    say(refusalWords(view, refusal));
  }

  // The window is the shell's to size. When it will not, that is said and nothing else changes.
  async function small(on: boolean): Promise<void> {
    const why = await compact.show(on);
    if (why !== null) say(on ? words.noCompact(why) : words.noFullWindow(why));
  }

  async function above(onTop: boolean): Promise<void> {
    const why = await compact.keepOnTop(onTop);
    if (why !== null) say(words.noOnTop(why));
  }

  // What was asked for on the tray icon and refused is said here too.
  $effect(() => link.refusals?.(refused));

  /** The two columns: the stage with the cover, and the panel beside it. */
  let split = $state<HTMLElement | null>(null);
  let stageMove: Animation | undefined;

  /** Shows or hides the queue. The stage moves with it (`moveStage`). */
  function toggleQueue(): void {
    if (beside) {
      queueShown = false;
      panel = "queue";
    } else {
      queueShown = true;
    }
    storeQueueHidden(!queueShown);
  }

  /**
   * The column beside the stage came or went, whoever asked: the queue's own button, or Chat,
   * Sync, the phone or Add tracks opened and closed while the queue is hidden. The stage moves
   * and grows into its new place instead of jumping there: measured where it is drawn, so a
   * second press while it moves turns it around from where it is (docs/design/motion.md). A
   * change of panel with the column standing moves nothing, and the panel is there at once.
   */
  let besideWas = untrack(() => beside);
  $effect.pre(() => {
    const now = beside;
    if (now === besideWas) return;
    besideWas = now;
    // Before the page changes: this is where the stage is drawn now.
    const stage = split?.firstElementChild;
    if (!(stage instanceof HTMLElement) || reducedMotion()) return;
    const before = stage.getBoundingClientRect();
    void tick().then(() => moveStage(stage, before));
  });

  function moveStage(stage: HTMLElement, before: DOMRect): void {
    stageMove?.cancel();
    if (!stage.isConnected) return;
    const after = stage.getBoundingClientRect();
    if (after.width === 0) return;
    const scale = before.width / after.width;
    const dx = before.left - after.left;
    const dy = before.top - after.top;
    if (Math.abs(dx) < 0.5 && Math.abs(dy) < 0.5 && Math.abs(scale - 1) < 0.002) return;
    stageMove = stage.animate(
      [
        { transformOrigin: "0 0", transform: `translate(${dx}px, ${dy}px) scale(${scale})` },
        { transformOrigin: "0 0", transform: "none" },
      ],
      { duration: springDuration(SPRING_SMOOTH), easing: springEasing(SPRING_SMOOTH) },
    );
  }

  /** Which face of the Pod is up. A change of it is one movement, as between screens. */
  const faceKey = $derived(
    view.stage === "over"
      ? "over"
      : !hosting && (view.stage === "connecting" || view.stage === "waiting")
        ? view.stage
        : hosting && face === "invite"
          ? "invite"
          : "player",
  );

  $effect(() => () => clearTimeout(noticeTimer));
</script>

{#if compact.on}
  <Compact
    {view}
    {telemetry}
    {art}
    {link}
    {notice}
    onTop={compact.onTop}
    onfull={() => void small(false)}
    ontop={(onTop) => void above(onTop)}
    onhome={onleave}
    onrefused={refused}
  />
{:else}
  <!-- The faces of a Pod stand in one place, and one gives way to the next as screens do. -->
  <Surface key={faceKey}>
  {#if view.stage === "over"}
    <Standby {view} onhome={onleave} {onjoin} {recap} />
  {:else if !hosting && (view.stage === "connecting" || view.stage === "waiting")}
    <Standby {view} onhome={onleave} />
  {:else if hosting && face === "invite"}
    <Invite {view} {link} {onleave} onrefused={refused} />
    <p class="note pod__said" class:pod__said--empty={notice === null} role="status">{notice ?? ""}</p>
  {:else}
  <div class="pod">
    <People
      {view}
      {notice}
      {link}
      oninvite={hosting ? () => (face = "invite") : undefined}
      {onleave}
      onrefused={refused}
    />

    <div class="pod__main">
      <div class="pod__split" class:pod__split--alone={!beside} bind:this={split}>
        <Stage {view} {art} {link} {onopenplayer} onrefused={refused} />
        {#if beside}
          <div class="pod__beside">
            <!-- Every panel in this column comes and goes the same way: the one arriving fades in
                 a moment after the one leaving has begun to fade out, both in the same place. -->
            {#if panel === "add"}
              <div class="pod__panel" transition:panelMotion>
              <AddTracks
                {reach}
                {art}
                {link}
                off={queueOff(view)}
                notes={reactionsOn(view)}
                who={whoIsThere}
                onclose={closeAdd}
                onrefused={refused}
              />
              </div>
            {:else if panel === "sync"}
              <div class="pod__panel" transition:panelMotion>
              <SyncPanel
                {view}
                {telemetry}
                {presets}
                {link}
                onclose={() => void closePanel("controls-sync")}
                onrefused={refused}
              />
              </div>
            {:else if panel === "control"}
              <div class="pod__panel" transition:panelMotion>
                <WebControl role={view.role} onclose={() => void closePanel("controls-phone")} />
              </div>
            {:else if panel === "chat"}
              <div class="pod__panel" transition:panelMotion>
                <Chat {view} {link} bind:draft={chatDraft} onclose={() => void closePanel("controls-chat")} onrefused={refused} />
              </div>
            {/if}
            <!-- Kept while another panel stands in its place, so its scroll and focus survive.
                 It fades with the same timings as the panels (lib/enter.ts, `screen`). -->
            <div class="pod__queue" data-away={panel !== "queue"} inert={panel !== "queue"}>
              <Queue {view} {art} {link} onadd={() => (panel = "add")} onrefused={refused} />
            </div>
          </div>
        {/if}
      </div>
    </div>

    <Controls
      {view}
      {viewAt}
      {telemetry}
      {link}
      queueShown={beside}
      syncOpen={panel === "sync"}
      controlOpen={panel === "control"}
      chatOpen={panel === "chat"}
      {chatUnread}
      onchat={() => (panel = panel === "chat" ? "queue" : "chat")}
      ontogglequeue={() => void toggleQueue()}
      onsync={() => (panel = panel === "sync" ? "queue" : "sync")}
      onwebcontrol={() => (panel = panel === "control" ? "queue" : "control")}
      oncompact={() => void small(true)}
      onrefused={refused}
    />
  </div>
  {/if}
  </Surface>
{/if}

<style>
  /* In a wide window the player keeps to a width a row of the queue can still be read across,
     and stands in the middle of it. A tall window lets it be wider, because the cover grows
     with the height and the queue keeps its share beside it. */
  .pod {
    width: min(100%, max(1280px, 160vh));
    height: 100%;
    margin: 0 auto;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
  }

  /* The cover is as large as the height allows, and the queue takes the rest of the width.
     The sizes are taken from this box, so the cover and the column it stands in agree. */
  .pod__main {
    container-type: size;
    min-height: 0;
    padding: var(--s2) var(--s6) var(--s5);
  }

  /* 118 pixels is what the stage keeps under the cover for the title and the artist. */
  .pod__split {
    height: 100%;
    display: grid;
    grid-template-columns: min(46cqw, max(160px, 100cqh - 118px)) minmax(0, 1fr);
    column-gap: var(--s8);
  }

  .pod__split--alone {
    grid-template-columns: min(70cqw, max(160px, 100cqh - 118px));
    justify-content: center;
  }

  /* The panels stand on one another in one cell, so one arriving and one leaving never push
     each other. */
  .pod__beside {
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
    padding-left: var(--s5);
    border-left: 1px solid var(--rule-soft);
  }

  .pod__beside > :global(*) {
    grid-area: 1 / 1;
    min-width: 0;
    min-height: 0;
  }

  .pod__panel {
    height: 100%;
  }

  /* The same as `screen` in lib/enter.ts: in on the enter curve after its lag, out faster on the
     exit curve. */
  .pod__queue {
    height: 100%;
    min-height: 0;
    transition: opacity var(--t-screen) var(--ease-enter) var(--t-screen-lag);
  }

  .pod__queue[data-away="true"] {
    opacity: 0;
    visibility: hidden;
    transition:
      opacity var(--t-screen-out) var(--ease-exit),
      visibility 0s linear var(--t-screen-out);
  }

  .pod__said {
    position: absolute;
    inset: auto 0 var(--s12);
    color: var(--fg);
    text-align: center;
    user-select: text;
    -webkit-user-select: text;
  }
  /* Kept in the page while empty, so a screen reader announces the words when they come. */
  .pod__said--empty {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
  }

  @media (prefers-reduced-motion: reduce) {
    .pod__queue,
    .pod__queue[data-away="true"] {
      transition: none;
    }
  }
</style>
