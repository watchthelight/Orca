<!-- <wtl> project: orca | file: apps/desktop/src/pod/Controls.svelte | author: watchthelight </wtl> -->
<!-- The lower edge of the Pod: where the track is, the three playback controls, this
     computer's volume, the line of measurements, and the ways to a smaller view: without the
     queue, or as the compact player. Playback belongs to the Pod, so a control here asks the
     host. The volume is this player's own and goes nowhere. -->
<script lang="ts">
  import {
    clock,
    positionAfter,
    type PodView,
    type Refusal,
    type Telemetry,
  } from "../lib/pod";
  import { unreadLabel } from "../lib/chat";
  import type { PodLink } from "../lib/session.svelte";
  import { steerOff, stripOf } from "../lib/standing";
  import { pod as words } from "../strings/pod";
  import Icon from "../ui/Icon.svelte";
  import Slider from "../ui/Slider.svelte";

  let {
    view,
    viewAt,
    telemetry,
    link,
    queueShown,
    syncOpen,
    controlOpen,
    chatOpen,
    chatUnread,
    onchat,
    onwebcontrol,
    ontogglequeue,
    onsync,
    oncompact,
    onrefused,
  }: {
    view: PodView;
    /** The page's clock when `view` arrived. */
    viewAt: number;
    telemetry: Telemetry | null;
    link: PodLink;
    queueShown: boolean;
    syncOpen: boolean;
    controlOpen: boolean;
    /** The Pod's chat stands beside the stage (2.1). */
    chatOpen: boolean;
    /** Lines said since the chat was last open. */
    chatUnread: number;
    onchat: () => void;
    onwebcontrol: (() => void) | undefined;
    ontogglequeue: () => void;
    onsync: () => void;
    /** Makes the window the compact player. */
    oncompact: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  /** The least time between two volume requests while the knob moves. */
  const VOLUME_EVERY_MS = 80;

  let beat = $state(0);
  /** Where the person holds the position knob, until the Pod has followed. */
  let scrub = $state<number | null>(null);
  let scrubTimer: ReturnType<typeof setTimeout> | undefined;
  /** The volume the person is setting, until the player reports it. */
  let level = $state<number | null>(null);
  let levelTimer: ReturnType<typeof setTimeout> | undefined;
  let lastVolumeAt = 0;

  /** What the chat's count says. While it fades out it still says its last number. */
  let countShown = $state("");
  $effect(() => {
    const label = unreadLabel(chatUnread);
    if (label !== "") countShown = label;
  });

  const phase = $derived(view.playback.timeline.state);
  const running = $derived(phase === "playing");
  /** The Pod plays or is about to, so the button in the middle pauses. */
  const going = $derived(running || phase === "preparing");
  const current = $derived(view.queue.current);
  const length = $derived(view.playback.duration_ms);
  const position = $derived.by(() => {
    void beat;
    return positionAfter(view, performance.now() - viewAt);
  });

  /** Why playback cannot be steered from here right now, or null when it can. */
  const off = $derived(steerOff(view));

  // While the Pod plays and the window is seen, the position moves with every frame the
  // screen draws, so the playhead glides instead of stepping. A window nobody sees is not given
  // frames, and nothing is computed for it.
  $effect(() => {
    if (!running) return;
    let frame = requestAnimationFrame(function step() {
      beat += 1;
      frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  });

  // A seek the person made is shown until the Pod's timeline has moved on.
  const generation = $derived(view.playback.timeline.generation);
  $effect(() => {
    void generation;
    scrub = null;
  });

  // The player reported a volume: that is the truth again.
  const reported = $derived(view.player.volume);
  $effect(() => {
    void reported;
    if (performance.now() - lastVolumeAt > 400) level = null;
  });

  async function ask(command: Parameters<PodLink["send"]>[0]): Promise<void> {
    const refusal = await link.send(command);
    if (refusal !== null) onrefused(refusal);
  }

  function act(command: Parameters<PodLink["send"]>[0], reason: string | null): void {
    if (reason === null) void ask(command);
  }

  function seek(to: number): void {
    scrub = to;
    clearTimeout(scrubTimer);
    scrubTimer = setTimeout(() => (scrub = null), 1500);
    void ask({ do: "seek", position_ms: Math.round(to) });
  }

  function volume(to: number, last: boolean): void {
    level = to;
    clearTimeout(levelTimer);
    levelTimer = setTimeout(() => (level = null), 1500);
    const now = performance.now();
    if (!last && now - lastVolumeAt < VOLUME_EVERY_MS) return;
    lastVolumeAt = now;
    void ask({ do: "volume", level: to });
  }

  $effect(() => () => {
    clearTimeout(scrubTimer);
    clearTimeout(levelTimer);
  });

  const strip = $derived(stripOf(view, telemetry));
</script>

<div class="controls">
  <div class="controls__time">
    <span class="controls__clock">{clock(scrub ?? position)}</span>
    <Slider
      value={scrub ?? position}
      max={Math.max(length, 1)}
      step={1000}
      glide
      label={words.position}
      valuetext={clock(scrub ?? position)}
      off={off}
      oninput={(value) => (scrub = value)}
      onchange={seek}
    />
    <span class="controls__clock controls__clock--end">{clock(length)}</span>
  </div>

  <div class="controls__row">
    <div class="controls__left">
      {#if strip !== null}
        <button
          id="controls-sync"
          class="strip corner"
          class:strip--stale={strip.stale}
          type="button"
          aria-expanded={syncOpen}
          title={strip.stale ? words.strip.stale : words.strip.open}
          onclick={onsync}
        >
          <span class="strip__dot" class:strip__dot--settled={strip.settled} aria-hidden="true"></span>
          <span class="sr">{strip.lock}</span>
          {strip.text}
        </button>
      {/if}
    </div>

    <div class="controls__transport">
      <button
        class="icon-button corner controls__step"
        type="button"
        aria-label={words.previous}
        aria-disabled={off !== null}
        title={off ?? words.previous}
        onclick={() => act({ do: "previous" }, off)}
      >
        <Icon name="previous" size={22} />
      </button>
      <button
        class="controls__play"
        type="button"
        aria-label={going ? words.pause : words.play}
        aria-disabled={off !== null}
        title={off ?? (going ? words.pause : words.play)}
        onclick={() =>
          act({ do: going ? "pause" : "play" }, off)}
      >
        <Icon name={going ? "pause" : "play"} size={22} />
      </button>
      <button
        class="icon-button corner controls__step"
        type="button"
        aria-label={words.next}
        aria-disabled={off !== null}
        title={off ?? words.next}
        onclick={() => act({ do: "next" }, off)}
      >
        <Icon name="next" size={22} />
      </button>
    </div>

    <div class="controls__right">
      <span class="controls__volume">
        <!-- Mutes this computer's player only: it goes on playing on the Pod's timeline, so the
             sound comes back in time. The level under the mute is kept. -->
        <button
          class="icon-button corner controls__mute"
          type="button"
          aria-label={words.mute}
          aria-pressed={view.player.muted}
          title={view.player.muted ? words.unmuteHint : words.muteHint}
          onclick={() => void ask({ do: "mute", muted: !view.player.muted })}
        >
          <Icon name={view.player.muted ? "muted" : "volume"} size={18} />
        </button>
        <Slider
          value={level ?? reported ?? 0}
          max={1}
          step={0.01}
          label={words.volume}
          valuetext={words.volumeValue((level ?? reported ?? 0) * 100)}
          off={reported === null ? words.noVolume : null}
          quiet
          oninput={(value) => volume(value, false)}
          onchange={(value) => volume(value, true)}
        />
      </span>
      <!-- A count on the icon's corner says how much was said since the chat was last open:
           up to nine, then "9+". It comes in and goes out with the chat's own fades, and a
           new number takes the old one's place without the count moving. The button's name
           says the whole number. -->
      <button
        id="controls-chat"
        class="icon-button corner controls__chat"
        class:controls__chat--new={chatUnread > 0}
        type="button"
        aria-label={chatUnread > 0 ? words.chat.openWith(chatUnread) : words.chat.open}
        aria-pressed={chatOpen}
        title={words.chat.open}
        onclick={onchat}
      >
        <Icon name="chat" />
        <span class="controls__count" data-shown={chatUnread > 0} aria-hidden="true">
          {#key countShown}
            <span class="controls__number">{countShown}</span>
          {/key}
        </span>
      </button>
      {#if onwebcontrol}
        <button
          id="controls-phone"
          class="icon-button corner"
          type="button"
          aria-label={words.webControl.title}
          aria-pressed={controlOpen}
          title={words.webControl.title}
          onclick={onwebcontrol}
        >
          <Icon name="phone" />
        </button>
      {/if}
      <button
        class="icon-button corner"
        type="button"
        aria-label={queueShown ? words.hideQueue : words.showQueue}
        aria-pressed={queueShown}
        title={queueShown ? words.hideQueue : words.showQueue}
        onclick={ontogglequeue}
      >
        <Icon name="queue" />
      </button>
      <button
        class="icon-button corner"
        type="button"
        aria-label={words.compactPlayer}
        title={words.compactPlayer}
        onclick={oncompact}
      >
        <Icon name="compact" />
      </button>
    </div>
  </div>
</div>

<style>
  .controls {
    padding: 0 var(--s6) var(--s2);
  }

  .controls__time {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding-top: var(--s3);
    border-top: 1px solid var(--rule-soft);
  }

  .controls__clock {
    min-width: 36px;
    font: var(--text-instrument);
    font-variant-numeric: tabular-nums;
    color: var(--fg-soft);
  }

  .controls__clock--end {
    text-align: right;
  }

  .controls__row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    height: 60px;
  }

  .controls__left {
    min-width: 0;
    display: flex;
  }

  /* The measurements: small, in the instrument face, always in this place. No frame and no
     heading. It opens the sync panel. */
  .strip {
    --r: var(--r-row);
    display: flex;
    align-items: center;
    gap: var(--s2);
    min-width: 0;
    height: 28px;
    margin-left: calc(-1 * var(--s2));
    padding: 0 var(--s2);
    border: 0;
    background: none;
    font: var(--text-instrument);
    font-variant-numeric: tabular-nums;
    color: var(--fg-soft);
    white-space: nowrap;
    overflow: hidden;
  }

  .strip:hover,
  .strip[aria-expanded="true"] {
    background: var(--wash);
    color: var(--fg);
  }

  .strip--stale {
    opacity: 0.5;
  }

  /* Hollow until the two players are held together, then filled. It does not move. */
  .strip__dot {
    flex: none;
    width: 7px;
    height: 7px;
    border: 1px solid var(--fg-soft);
    border-radius: 50%;
  }

  .strip__dot--settled {
    border-color: var(--presence);
    background: var(--presence);
  }

  .controls__transport {
    display: flex;
    align-items: center;
    gap: var(--s4);
  }

  .controls__step {
    width: 40px;
    height: 40px;
    color: var(--fg);
  }

  /* The one filled control on the screen. */
  .controls__play {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--solid);
    color: var(--on-solid);
    transition:
      background-color var(--t-press) var(--ease),
      scale var(--t-press) var(--ease);
  }

  .controls__play:hover {
    background: var(--solid-hover);
  }

  .controls__play:active {
    background: var(--solid-press);
    scale: 0.97;
  }

  .controls__play[aria-disabled="true"]:hover,
  .controls__play[aria-disabled="true"]:active {
    background: var(--solid);
    scale: none;
  }

  .controls__right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--s3);
  }

  .controls__volume {
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 164px;
    color: var(--fg-soft);
  }

  .icon-button[aria-pressed="true"] {
    color: var(--fg);
  }

  .controls__chat {
    position: relative;
  }

  .controls__chat--new {
    color: var(--fg);
  }

  /* The count of new lines: a small solid round on the icon's upper right corner, in the
     colours of the one solid button, so it reads on every sky and over every cover. One
     figure makes it a circle, "9+" a short pill. It fades in a little under its size and
     fades out faster than it came, as everything that opens here does (docs/design/motion.md,
     "Dialogs and menus"): never from nothing, and with no spring. */
  .controls__count {
    position: absolute;
    top: 0;
    left: 17px;
    display: grid;
    place-items: center;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 8px;
    background: var(--solid);
    color: var(--on-solid);
    font: var(--text-meta);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
    opacity: 0;
    scale: 0.97;
    transition:
      opacity var(--t-exit) var(--ease-exit),
      scale var(--t-exit) var(--ease-exit);
  }

  .controls__count[data-shown="true"] {
    opacity: 1;
    scale: 1;
    transition:
      opacity var(--t-enter) var(--ease-enter),
      scale var(--t-enter) var(--ease-enter);
  }

  /* A new number comes up into the old one's place. */
  .controls__number {
    grid-area: 1 / 1;
    animation: count-in var(--t-state) var(--ease-enter);
  }

  @keyframes count-in {
    from {
      opacity: 0.4;
      translate: 0 2px;
    }
  }

  @media (forced-colors: active) {
    .controls__play {
      border: 1px solid ButtonText;
    }

    .controls__count {
      forced-color-adjust: none;
      background: Highlight;
      color: HighlightText;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .controls__play,
    .controls__count,
    .controls__count[data-shown="true"] {
      transition: none;
    }

    .controls__number {
      animation: none;
    }
  }
</style>
