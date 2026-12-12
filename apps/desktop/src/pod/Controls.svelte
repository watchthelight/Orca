<!-- <wtl> project: orca | file: apps/desktop/src/pod/Controls.svelte | author: watchthelight </wtl> -->
<!-- The lower edge of the Pod: where the track is, the three playback controls, this
     computer's volume, the line of measurements, and the ways to a smaller view: without the
     queue, or as the compact player. Playback belongs to the Pod, so a control here asks the
     host. The volume is this player's own and goes nowhere. -->
<script lang="ts">
  import {
    clock,
    positionAfter,
    type LockState,
    type PodView,
    type Refusal,
    type Telemetry,
  } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { steerOff } from "../lib/standing";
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
    ontogglequeue: () => void;
    onsync: () => void;
    /** Makes the window the compact player. */
    oncompact: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  /** How often the position is carried forward between two reports. */
  const TICK_MS = 250;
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

  $effect(() => {
    if (!running) return;
    const timer = setInterval(() => {
      if (document.visibilityState === "visible") beat += 1;
    }, TICK_MS);
    return () => clearInterval(timer);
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

  // The line of measurements. A part is shown when the engine has a number for it.
  const lockWords: Record<LockState, string> = {
    locked: words.inSync,
    acquiring: words.syncing,
    correcting: words.syncing,
    cooldown: words.inSync,
    stabilizing: words.syncing,
    holding: words.syncing,
    idle: "",
    other: "",
  };
  const strip = $derived.by(() => {
    if (telemetry === null) return null;
    const parts: string[] = [];
    if (telemetry.path !== null) parts.push(words.strip.path[telemetry.path.kind]);
    const rtt = telemetry.path?.rtt_us ?? telemetry.clock?.rtt_us ?? null;
    if (rtt !== null) parts.push(words.strip.rtt(rtt / 1000));
    if (telemetry.clock !== null) parts.push(words.strip.offset(telemetry.clock.offset_us / 1000));
    if (telemetry.mine.error_ms !== null) parts.push(words.strip.drift(telemetry.mine.error_ms));
    if (parts.length === 0) return null;
    const lock = telemetry.mine.lock;
    return {
      text: parts.join(" \u00b7 "),
      lock: lockWords[lock],
      settled: lock === "locked" || lock === "cooldown",
      stale: telemetry.clock?.stale === true,
    };
  });
</script>

<div class="controls">
  <div class="controls__time">
    <span class="controls__clock">{clock(scrub ?? position)}</span>
    <Slider
      value={scrub ?? position}
      max={Math.max(length, 1)}
      step={1000}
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
        <Icon name="volume" size={18} />
        <Slider
          value={level ?? reported ?? 0}
          max={1}
          step={0.01}
          label={words.volume}
          valuetext={`${Math.round((level ?? reported ?? 0) * 100)} %`}
          off={reported === null ? words.noVolume : null}
          quiet
          oninput={(value) => volume(value, false)}
          onchange={(value) => volume(value, true)}
        />
      </span>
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
    font: var(--text-meta);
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
    scale: 0.96;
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
    width: 132px;
    color: var(--fg-soft);
  }

  .icon-button[aria-pressed="true"] {
    color: var(--fg);
  }

  @media (forced-colors: active) {
    .controls__play {
      border: 1px solid ButtonText;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .controls__play {
      transition: none;
    }
  }
</style>
