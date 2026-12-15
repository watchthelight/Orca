<!-- <wtl> project: orca | file: apps/desktop/src/ui/Slider.svelte | author: watchthelight </wtl> -->
<!-- A value on a line: the position in a track, the volume, a sync setting. It is the
     browser's own range control, so the keyboard and screen readers work as they do
     everywhere, drawn as a thin line with a round knob. -->
<script lang="ts">
  let {
    value,
    min = 0,
    max,
    step = 1,
    label,
    valuetext,
    off = null,
    quiet = false,
    glide = false,
    oninput,
    onchange,
  }: {
    value: number;
    min?: number;
    max: number;
    step?: number;
    /** What the value is, for screen readers. */
    label: string;
    /** The value in words, where the bare number says too little. */
    valuetext?: string | undefined;
    /** Why the value cannot be changed right now, or null when it can. */
    off?: string | null;
    /** The knob shows only while the line is pointed at or has the focus. */
    quiet?: boolean;
    /**
     * The value moves on its own (the position in a playing track). The browser rounds a range
     * control's value to its step, which made the knob jump once per step; a gliding slider
     * takes any value, and the keys still move it by `step`.
     */
    glide?: boolean;
    /** Called while the knob moves. */
    oninput?: ((value: number) => void) | undefined;
    /** Called once the knob is let go. */
    onchange?: ((value: number) => void) | undefined;
  } = $props();

  /** Keys move a gliding slider by its step, as they move any other. */
  function keyed(event: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    if (!glide) return;
    const page = Math.max(step, (max - min) / 10);
    const moves: Record<string, number> = {
      ArrowRight: step,
      ArrowUp: step,
      ArrowLeft: -step,
      ArrowDown: -step,
      PageUp: page,
      PageDown: -page,
    };
    let to: number;
    if (event.key in moves) to = value + (moves[event.key] ?? 0);
    else if (event.key === "Home") to = min;
    else if (event.key === "End") to = max;
    else return;
    event.preventDefault();
    to = Math.min(max, Math.max(min, to));
    oninput?.(to);
    onchange?.(to);
  }

  const at = $derived(max > min ? ((Math.min(max, Math.max(min, value)) - min) / (max - min)) * 100 : 0);

  // A gliding slider moves with every frame the screen draws. Moving the range control itself
  // that often made the browser lay the page out on every frame (one layout for each frame of
  // a playing track, measured in the window on 2026-12-15). So the control is moved a step at
  // a time, unseen, and what is seen is drawn over it and moved by `transform` alone, which
  // needs no layout. While the knob is in the hand the control has the exact value.
  let inHand = $state(false);
  const held = $derived(glide && !inHand ? Math.round(value / step) * step : value);
</script>

<span class="slider" class:slider--quiet={quiet} class:slider--glide={glide} title={off ?? undefined}>
  <input
    class="slider__line"
    type="range"
    {min}
    {max}
    step={glide ? "any" : step}
    value={held}
    aria-label={label}
    aria-valuetext={valuetext}
    disabled={off !== null}
    style:--at={glide ? null : `${at}%`}
    onkeydown={keyed}
    onpointerdown={() => (inHand = true)}
    onpointerup={() => (inHand = false)}
    onpointercancel={() => (inHand = false)}
    oninput={(event) => oninput?.(event.currentTarget.valueAsNumber)}
    onchange={(event) => onchange?.(event.currentTarget.valueAsNumber)}
  />
  {#if glide}
    <span class="slider__fill" aria-hidden="true" style:transform="scaleX({at / 100})"></span>
    <span class="slider__run" aria-hidden="true" style:transform="translateX({at}%)">
      <span class="slider__knob"></span>
    </span>
  {/if}
</span>

<style>
  .slider {
    position: relative;
    flex: 1;
    display: flex;
    min-width: 0;
  }

  .slider__line {
    appearance: none;
    -webkit-appearance: none;
    flex: 1;
    min-width: 0;
    height: 20px;
    margin: 0;
    background: none;
  }

  .slider__line::-webkit-slider-runnable-track {
    height: 2px;
    border-radius: 1px;
    background: linear-gradient(to right, var(--fg) var(--at), var(--rule) var(--at));
  }

  .slider__line::-webkit-slider-thumb {
    appearance: none;
    -webkit-appearance: none;
    width: 12px;
    height: 12px;
    margin-top: -5px;
    border-radius: 50%;
    background: var(--fg);
    transition:
      scale var(--t-press) var(--ease),
      opacity var(--t-state) var(--ease);
  }

  .slider__line:active::-webkit-slider-thumb {
    scale: 1.2;
  }

  /* A gliding slider: the control's own line is bare and its knob unseen. The part that is
     played and the knob are drawn over it, in the same places, and take no pointer. */
  .slider--glide .slider__line::-webkit-slider-runnable-track {
    background: var(--rule);
  }

  .slider--glide .slider__line::-webkit-slider-thumb {
    opacity: 0;
  }

  .slider__fill,
  .slider__run {
    position: absolute;
    pointer-events: none;
    will-change: transform;
  }

  .slider__fill {
    inset: 9px 0 auto;
    height: 2px;
    border-radius: 1px;
    background: var(--fg);
    transform-origin: left center;
  }

  /* As wide as the knob's centre can travel, so a shift by a share of its own width puts the
     knob where the control's own knob is. */
  .slider__run {
    inset: 0 6px;
  }

  .slider__knob {
    position: absolute;
    left: -6px;
    top: 4px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--fg);
    transition:
      scale var(--t-press) var(--ease),
      opacity var(--t-state) var(--ease);
  }

  .slider__line:active ~ .slider__run .slider__knob {
    scale: 1.2;
  }

  .slider--quiet .slider__knob {
    opacity: 0;
  }

  .slider--quiet .slider__line:hover ~ .slider__run .slider__knob,
  .slider--quiet .slider__line:focus-visible ~ .slider__run .slider__knob {
    opacity: 1;
  }

  .slider__line:disabled ~ .slider__fill {
    opacity: 0.45;
  }

  .slider__line:disabled ~ .slider__run .slider__knob {
    opacity: 0;
  }

  .slider--quiet .slider__line::-webkit-slider-thumb {
    opacity: 0;
  }

  .slider--quiet .slider__line:hover::-webkit-slider-thumb,
  .slider--quiet .slider__line:focus-visible::-webkit-slider-thumb {
    opacity: 1;
  }

  .slider__line:focus-visible {
    outline-offset: 4px;
  }

  .slider__line:disabled {
    opacity: 0.45;
    pointer-events: none;
  }

  .slider__line:disabled::-webkit-slider-thumb {
    opacity: 0;
  }

  @media (forced-colors: active) {
    .slider__line::-webkit-slider-runnable-track {
      background: CanvasText;
    }

    .slider__line::-webkit-slider-thumb {
      background: Highlight;
    }

    .slider--glide .slider__line::-webkit-slider-runnable-track,
    .slider__fill {
      background: CanvasText;
    }

    .slider__knob {
      background: Highlight;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .slider__line::-webkit-slider-thumb,
    .slider__knob {
      transition: none;
    }
  }
</style>
