<!-- <wtl> project: orca | file: apps/desktop/src/pod/SyncPanel.svelte | author: watchthelight </wtl> -->
<!-- The sync panel: what the engine measured about the connection and the two players, and
     the few values that steer how the players are held together. Every number here is one the
     engine reported. A value it has not measured is left out or named as not measured. -->
<script lang="ts">
  import {
    friend,
    others,
    reportOf,
    presetOf,
    type PodView,
    type PresetName,
    type Presets,
    type Refusal,
    type Telemetry,
    type Tuning,
  } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { pod as words } from "../strings/pod";
  import Icon from "../ui/Icon.svelte";
  import Slider from "../ui/Slider.svelte";

  let {
    view,
    telemetry,
    presets,
    link,
    onclose,
    onrefused,
  }: {
    view: PodView;
    telemetry: Telemetry | null;
    presets: Presets | null;
    link: PodLink;
    onclose: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  /** How long a value the person set is shown before the engine's own is trusted again. */
  const SETTLE_MS = 2500;

  /** Values the person is setting, until the engine reports them back. */
  let draft = $state<Tuning | null>(null);
  let settle: ReturnType<typeof setTimeout> | undefined;
  let exported = $state<string | null>(null);

  const tuning = $derived(draft ?? telemetry?.tuning ?? presets?.balanced ?? null);
  const preset = $derived<PresetName | null>(
    tuning === null || presets === null ? null : presetOf(tuning, presets),
  );
  const friendName = $derived(friend(view)?.name ?? null);
  const following = $derived(view.player.follow !== "independent");

  // The host is the clock, so on the host these come from what the guest measured.
  const clockNumbers = $derived.by(() => {
    if (telemetry === null) return null;
    if (telemetry.clock !== null) {
      const { offset_us, uncertainty_us, stale } = telemetry.clock;
      return { offset_us, uncertainty_us, stale };
    }
    const theirs = telemetry.theirs;
    if (theirs === null || theirs.offset_us === null || theirs.uncertainty_us === null) return null;
    return { offset_us: theirs.offset_us, uncertainty_us: theirs.uncertainty_us, stale: false };
  });
  const rtt = $derived(
    telemetry?.path?.rtt_us ?? telemetry?.clock?.rtt_us ?? telemetry?.theirs?.rtt_us ?? null,
  );

  function ms(us: number): number {
    return us / 1000;
  }

  async function ask(command: Parameters<PodLink["send"]>[0]): Promise<void> {
    const refusal = await link.send(command);
    if (refusal !== null) onrefused(refusal);
  }

  function hold(next: Tuning): void {
    draft = next;
    clearTimeout(settle);
    settle = setTimeout(() => (draft = null), SETTLE_MS);
  }

  function set(key: keyof Tuning, value: number, send: boolean): void {
    if (tuning === null) return;
    const next = { ...tuning, [key]: value };
    hold(next);
    if (send) void ask({ do: "tuning", tuning: next });
  }

  function choose(name: Exclude<PresetName, "custom">): void {
    if (presets === null || tuning === null) return;
    // A preset leaves the shift the person set by hand alone.
    const next = { ...presets[name], offset_ms: tuning.offset_ms };
    hold(next);
    void ask({ do: "tuning", tuning: next });
  }

  function restore(): void {
    if (presets === null) return;
    hold(presets.balanced);
    void ask({ do: "tuning", tuning: presets.balanced });
  }

  /** The measurements without anything that names a person, a track or a Pod. */
  async function exportDiagnostics(): Promise<void> {
    const other = friend(view);
    const report = {
      app: "Orca",
      exported_at: new Date().toISOString(),
      role: view.role,
      stage: view.stage,
      telemetry,
      player: {
        provider: view.player.provider,
        state: view.player.state,
        caps: view.player.caps,
        follow: view.player.follow,
        preview: view.player.preview,
        parked: view.player.parked,
      },
      other_side: other === null ? null : { provider: other.provider, presence: other.presence },
      // No length of the track: to the millisecond it would all but name the recording.
      playback: {
        state: view.playback.timeline.state,
        readiness: view.playback.readiness,
        failure: view.playback.failure,
      },
      queue: {
        rev: view.queue.rev,
        repeat: view.queue.repeat,
        upcoming: view.queue.upcoming.length,
      },
    };
    try {
      await navigator.clipboard.writeText(JSON.stringify(report, null, 2));
      exported = words.exported;
    } catch (error) {
      exported = words.notCopied(error instanceof Error ? error.message : String(error));
    }
  }

  $effect(() => () => clearTimeout(settle));
</script>

<section class="sync" aria-labelledby="sync-title">
  <header class="sync__head">
    <button
      class="icon-button corner"
      type="button"
      aria-label={words.close}
      title={words.close}
      onclick={onclose}
    >
      <Icon name="arrow-left" />
    </button>
    <h2 id="sync-title" class="sync__title">{words.sync}</h2>
  </header>

  <div class="sync__body">
    {#if telemetry?.relay_ignored}
      <p class="sync__note" role="status">{words.relayIgnored}</p>
    {/if}

    {#if tuning !== null && presets !== null}
      <div class="sync__group">
        <h3 id="sync-preset" class="sync__label">{words.preset}</h3>
        <div class="sync__presets" role="radiogroup" aria-labelledby="sync-preset">
          {#each ["balanced", "precision", "smooth"] as const as name (name)}
            <button
              class="button button--line corner sync__preset"
              type="button"
              role="radio"
              aria-checked={preset === name}
              onclick={() => choose(name)}
            >
              {words.presets[name]}
            </button>
          {/each}
          {#if preset === "custom"}
            <span class="sync__custom">{words.presets.custom}</span>
          {/if}
        </div>
      </div>

      <div class="sync__group">
        <label class="sync__setting" title={words.tips.threshold}>
          <span class="sync__name">{words.threshold}</span>
          <span class="sync__value">{words.ms(tuning.threshold_ms)}</span>
          <Slider
            value={tuning.threshold_ms}
            min={presets.limits.threshold_ms.least}
            max={presets.limits.threshold_ms.most}
            step={presets.limits.threshold_ms.step}
            label={words.threshold}
            valuetext={words.ms(tuning.threshold_ms)}
            oninput={(value) => set("threshold_ms", value, false)}
            onchange={(value) => set("threshold_ms", value, true)}
          />
        </label>
        <label class="sync__setting" title={words.tips.interval}>
          <span class="sync__name">{words.interval}</span>
          <span class="sync__value">{words.seconds(tuning.cooldown_ms)}</span>
          <Slider
            value={tuning.cooldown_ms}
            min={presets.limits.cooldown_ms.least}
            max={presets.limits.cooldown_ms.most}
            step={presets.limits.cooldown_ms.step}
            label={words.interval}
            valuetext={words.seconds(tuning.cooldown_ms)}
            oninput={(value) => set("cooldown_ms", value, false)}
            onchange={(value) => set("cooldown_ms", value, true)}
          />
        </label>
        <label class="sync__setting" title={words.tips.manualOffset}>
          <span class="sync__name">{words.manualOffset}</span>
          <span class="sync__value">{words.signedMs(tuning.offset_ms)}</span>
          <Slider
            value={tuning.offset_ms}
            min={presets.limits.offset_ms.least}
            max={presets.limits.offset_ms.most}
            step={presets.limits.offset_ms.step}
            label={words.manualOffset}
            valuetext={words.signedMs(tuning.offset_ms)}
            oninput={(value) => set("offset_ms", value, false)}
            onchange={(value) => set("offset_ms", value, true)}
          />
        </label>
        <p class="note">{words.tradeOff}</p>
      </div>
    {/if}

    <div class="sync__group">
      <button
        class="sync__switch"
        type="button"
        role="switch"
        aria-checked={following}
        title={words.tips.follow}
        onclick={() => void ask({ do: "follow", on: !following })}
      >
        <span class="sync__name">{words.follow}</span>
        <span class="sync__track" aria-hidden="true"></span>
      </button>
      <div class="sync__actions">
        <button class="button button--line corner" type="button" onclick={() => void ask({ do: "resync" })}>
          {words.resync}
        </button>
        {#if view.role === "guest"}
          <button
            class="button button--line corner"
            type="button"
            onclick={() => void ask({ do: "reset_clock" })}
          >
            {words.resetClock}
          </button>
        {/if}
        <button class="button button--quiet corner" type="button" onclick={restore}>
          {words.restoreDefaults}
        </button>
        <button class="button button--quiet corner" type="button" onclick={exportDiagnostics}>
          {words.exportDiagnostics}
        </button>
      </div>
      {#if exported !== null}
        <p class="note" role="status">{exported}</p>
      {/if}
    </div>

    <!-- What was measured comes last. Whoever opens this panel to correct something finds the
         preset, the three settings and Resync first; in a small window the measurements took
         the whole first view and pushed those under the edge. -->
    {#if telemetry !== null}
      <dl class="sync__facts">
        <dt title={words.tips.transport}>{words.transport}</dt>
        <dd>{telemetry.path === null ? words.notMeasured : words.paths[telemetry.path.kind]}</dd>
        <dt title={words.tips.latency}>{words.latency}</dt>
        <dd>{rtt === null ? words.notMeasured : words.ms(ms(rtt))}</dd>
        {#if telemetry.pings !== null}
          <dt title={words.tips.jitter}>{words.jitter}</dt>
          <dd>
            {telemetry.pings.jitter_us === null
              ? words.notMeasured
              : words.ms(ms(telemetry.pings.jitter_us))}
          </dd>
        {/if}
        <dt title={words.tips.offset}>{words.offset}</dt>
        <dd class:sync__stale={clockNumbers?.stale} title={clockNumbers?.stale ? words.strip.stale : undefined}>
          {clockNumbers === null
            ? words.notMeasured
            : words.plusMinus(ms(clockNumbers.offset_us), ms(clockNumbers.uncertainty_us))}
        </dd>
        <dt title={words.tips.drift}>{words.drift}</dt>
        <dd>
          {telemetry.mine.error_ms === null ? words.notMeasured : words.signedMs(telemetry.mine.error_ms)}
        </dd>
        {#each others(view) as person (person.id)}
          {@const report = reportOf(view, telemetry, person.id)}
          {#if report !== null}
            <dt>{words.driftOf(person.name)}</dt>
            <dd>{report.error_ms === null ? words.notMeasured : words.signedMs(report.error_ms)}</dd>
          {/if}
        {/each}
        <dt title={words.tips.playLatency}>{words.playLatency}</dt>
        <dd>{words.ms(telemetry.mine.play_latency_ms)}</dd>
        <dt>{words.corrections}</dt>
        <dd>{telemetry.mine.corrections}</dd>
        <dt>{words.lastCorrection}</dt>
        <dd>
          {telemetry.mine.last_correction_ago_ms === null
            ? words.never
            : words.secondsAgo(Math.round(telemetry.mine.last_correction_ago_ms / 1000))}
        </dd>
      </dl>
    {/if}
    <p class="note">{words.reported}</p>
  </div>
</section>

<style>
  .sync {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
  }

  .sync__head {
    display: flex;
    align-items: center;
    gap: var(--s1);
    height: 40px;
    margin-left: calc(-1 * var(--s1));
  }

  .sync__title {
    font: var(--text-heading);
  }

  .sync__body {
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--rule) transparent;
    display: grid;
    align-content: start;
    gap: var(--s6);
    padding: var(--s2) var(--s3) var(--s4) var(--s2);
  }

  .sync__note {
    margin-bottom: var(--s3);
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  /* Measurements, as they are read: the name, and the value in the instrument face. */
  .sync__facts {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    column-gap: var(--s4);
    user-select: text;
    -webkit-user-select: text;
  }

  .sync__facts dt,
  .sync__facts dd {
    padding: 6px 0;
    border-bottom: 1px solid var(--rule-soft);
  }

  .sync__facts dt {
    color: var(--fg-soft);
  }

  .sync__facts dd {
    font: var(--text-instrument);
    line-height: 20px;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .sync__stale {
    opacity: 0.5;
  }

  .sync__group {
    display: grid;
    gap: var(--s3);
  }

  .sync__label {
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg-soft);
  }

  .sync__presets {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .sync__preset {
    height: 32px;
    padding: 0 var(--s3);
    font: var(--text-body);
  }

  .sync__preset[aria-checked="true"] {
    border-color: var(--solid);
    background: var(--solid);
    color: var(--on-solid);
  }

  .sync__custom {
    margin-left: var(--s1);
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .sync__setting {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    column-gap: var(--s4);
    align-items: baseline;
  }

  .sync__setting > :global(.slider) {
    grid-column: 1 / -1;
  }

  .sync__value {
    font: var(--text-instrument);
    line-height: 20px;
    font-variant-numeric: tabular-nums;
  }

  .sync__switch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
  }

  .sync__track {
    position: relative;
    width: 36px;
    height: 20px;
    border: 1px solid var(--rule);
    border-radius: 10px;
    transition: background-color var(--t-press) var(--ease);
  }

  .sync__track::after {
    content: "";
    position: absolute;
    inset: 3px auto 3px 3px;
    width: 12px;
    border-radius: 50%;
    background: var(--fg-soft);
    transition: translate var(--t-press) var(--ease);
  }

  .sync__switch[aria-checked="true"] .sync__track {
    border-color: var(--solid);
    background: var(--solid);
  }

  .sync__switch[aria-checked="true"] .sync__track::after {
    background: var(--on-solid);
    translate: 16px 0;
  }

  .sync__actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s2);
  }

  @media (prefers-reduced-motion: reduce) {
    .sync__track,
    .sync__track::after {
      transition: none;
    }
  }
</style>
