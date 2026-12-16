<!-- <wtl> project: orca | file: apps/desktop/src/chrome/Stars.svelte | author: watchthelight </wtl> -->
<!-- The night sky behind the window (docs/design/milky-way.md): the stars of the Hipparcos
     catalogue and the Milky Way from NASA's map, where they stand over the listener's place at
     this moment, turning with the Earth. The stars come out as the sky goes dark (`--stars`,
     lib/sky.ts), the bright ones first; the Milky Way only once the sun is past astronomical
     twilight (lib/heavens.ts).

     It draws only when something changed: the sky turned by a third of a pixel at the corners,
     the window changed size, the dark deepened. Not while the window is hidden or minimized, not
     while a cover lights the window over it, and for whoever asked Windows for less motion only
     once a minute, with the rest of the sky. Nothing is loaded until the first dark, and the GPU's
     memory is given back a while after the dark ends.

     Where WebGL 2 is not there the seeded stars of before stand in (lib/stars.ts). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { minutesNow } from "../lib/dial";
  import { glowOf, horizonOf, instantOf, levelFor, placeOrDefault, redrawMs } from "../lib/heavens";
  import { bezier } from "../lib/enter";
  import { skyFadeMs, skyNow, watchDarkAhead, watchSky, type SkyState } from "../lib/livesky";
  import { EASE, reducedMotion } from "../lib/motion";
  import { NightSky, type SkyFrame } from "../lib/nightsky";
  import { heldSkyMap } from "../lib/skyfetch";
  import { skyPlace } from "../lib/profile";
  import { skyAt } from "../lib/sky";
  import { STAR_RISE, STARS } from "../lib/stars";
  import glowUrl from "../assets/sky/glow-4k.bin?url";
  import tintUrl from "../assets/sky/colour.bin?url";
  import starsUrl from "../assets/sky/stars.bin?url";

  let {
    /** A cover lights the window over the sky, so the sky is not seen. */
    covered = false,
  }: { covered?: boolean } = $props();

  /** How long the sky's memory is kept after the dark ends, in case it comes back (a hand on
   * the dial going to and fro over dusk). */
  const KEEP_MS = 5 * 60_000;

  /** The ease of light in the background (`--ease-ambient`), for the finer map fading in. */
  const ambient = bezier(...(EASE.ambient.match(/[\d.]+/g)!.map(Number) as [number, number, number, number]));

  let canvas: HTMLCanvasElement | undefined = $state();
  /** No WebGL 2, or the maps did not load: the seeded stars stand in. */
  let fallback = $state(false);
  let sky: NightSky | null = null;
  let loading: Promise<void> | null = null;
  let skyState: SkyState = skyNow();
  let width = 0;
  let height = 0;
  let pending = 0;
  let next: ReturnType<typeof setTimeout> | null = null;
  let release: ReturnType<typeof setTimeout> | null = null;
  let coveredNow = false;

  $effect(() => {
    coveredNow = covered;
    if (!covered) ask();
  });

  /** What the sky shows at this moment: the real sky now, or that of a time held on the dial. */
  function frameNow(now: Date): (SkyFrame & { turning: boolean }) | null {
    if (skyState.source === "sunrise" || skyState.minutes === null || skyState.elevation === null) return null;
    const live = skyState.source === "sun";
    const when = live ? now : instantOf(skyState.minutes, now);
    // The real sun moves between the sky's paintings once a minute: its elevation is worked out
    // for this very moment, so the dark deepens without steps.
    const elevation = live ? skyState.day.elevationAt(minutesNow(now)) : skyState.elevation;
    const stars = skyAt(elevation).stars;
    const glow = glowOf(elevation);
    if (stars <= 0 && glow <= 0) return null;
    const place = placeOrDefault(skyPlace(), when);
    return { horizon: horizonOf(when, place.lat, place.lon), stars, glow, turning: live };
  }

  /** Asks for a draw on the next frame. */
  function ask(): void {
    if (pending !== 0 || typeof requestAnimationFrame !== "function") return;
    pending = requestAnimationFrame(() => {
      pending = 0;
      draw();
    });
  }

  function forget(): void {
    if (next !== null) clearTimeout(next);
    next = null;
  }

  /** The sky is being made ready ahead of the dark (`prepare`) and has not drawn yet. */
  let ahead = false;

  /**
   * The dark may come soon (lib/livesky.ts, `darkAhead`): the canvas gets its context, the
   * shaders are built and the maps go to the GPU now, in a quiet moment, and not on the first
   * dark frame under a hand on the dial, where that held the page for 13 to 15 ms
   * (docs/design/sun-dial-frames.md, "The night sky ahead"). It is let go again like a dark
   * that ended, if no dark comes.
   */
  function prepare(): void {
    if (sky !== null || fallback || canvas === undefined || width === 0 || document.hidden) return;
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    ahead = true;
    start();
  }

  function draw(): void {
    forget();
    if (document.hidden || coveredNow || fallback || canvas === undefined || width === 0) return;
    const now = new Date();
    const frame = frameNow(now);
    if (frame === null) {
      if (sky !== null) {
        if (ahead && sky.ready()) {
          // One whole sky, so that the card has built what draws it. It is cleared again in
          // the same task, before the window is drawn, and never seen.
          ahead = false;
          const place = placeOrDefault(skyPlace(), now);
          sky.draw({ horizon: horizonOf(now, place.lat, place.lon), stars: 1, glow: 1 }, devicePixelRatio);
        } else if (ahead && loading !== null) {
          // The shaders are still being built on another thread: look again on the next frame.
          void loading.then(() => ask());
        }
        sky.draw({ horizon: [1, 0, 0, 0, 1, 0, 0, 0, 1], stars: 0, glow: 0 }, devicePixelRatio);
        release ??= setTimeout(letGo, KEEP_MS);
      }
      return;
    }
    ahead = false;
    if (release !== null) clearTimeout(release);
    release = null;
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    if (sky === null || !sky.ready()) {
      start();
      return;
    }
    const fading = fineNow();
    const began = performance.now();
    // Under a hand on the dial no tile of the finer map is fetched (lib/nightsky.ts,
    // `fetching`). The hand's letting go paints the sky once more, which draws this again.
    sky.fetching = !("skyHand" in document.documentElement.dataset);
    sky.draw(frame, devicePixelRatio);
    // For scripts/probes/night-sky.mjs, which watches for it: how long each draw held the page's
    // thread. Only the last is kept, so a night of draws does not pile up.
    performance.clearMeasures("orca:night-sky draw");
    performance.measure("orca:night-sky draw", { start: began });
    if (sky.hasDetail() && fineFrom === null && sky.fine < 1 && sky.detailInHand()) {
      // The finer map's tiles in view are all on the GPU: it fades in with the sky's own time
      // and ease (`--t-sky`), or at once where the sky has no fade or is not lit yet.
      if (frame.glow <= 0 || skyFadeMs() === 0) sky.fine = 1;
      else fineFrom = performance.now();
      ask();
      return;
    }
    if (fading) {
      ask();
      return;
    }
    if (frame.turning) next = setTimeout(ask, reducedMotion() ? 60_000 : redrawMs(width, height));
  }

  /** When the finer map began to fade in, or null when it is not fading. */
  let fineFrom: number | null = null;

  /** Sets how far the finer map shows for this draw. True while it is still fading. */
  function fineNow(): boolean {
    if (sky === null || fineFrom === null) return false;
    const t = (performance.now() - fineFrom) / Math.max(1, skyFadeMs());
    sky.fine = ambient(Math.min(1, t));
    if (t < 1) return true;
    // For scripts/probes/sky-ahead.mjs: the fade, start to end.
    performance.measure("orca:night-sky fine faded in", { start: fineFrom });
    fineFrom = null;
    return false;
  }

  /** The first dark: the canvas gets its context and the maps go to the GPU. */
  function start(): void {
    if (loading !== null) {
      // The shaders are built on another thread: look again on the next frame.
      void loading.then(() => requestAnimationFrame(() => ask()));
      return;
    }
    if (canvas === undefined) return;
    sky = NightSky.on(canvas);
    if (sky === null) {
      fallback = true;
      return;
    }
    sky.onReady = ask;
    const made = sky;
    loading = Promise.all(
      [glowUrl, tintUrl, starsUrl].map((url) =>
        fetch(url).then((answer) => {
          if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
          return answer.arrayBuffer();
        }),
      ),
    )
      .then(([glow, tint, stars]) => made.load(glow!, tint!, stars!))
      .then(() => wantDetail())
      .catch((error: unknown) => {
        console.warn("night sky:", error);
        made.dispose();
        sky = null;
        fallback = true;
      });
    const began = performance.now();
    void loading.then(() => {
      performance.measure("orca:night-sky load", { start: began });
      ask();
    });
  }

  /** The finer map this window needs, once the shell has given it, or null. Only that one is
   * held: a window that needs 8192 does not carry the 16384 map (61 MB) and its tiles. */
  let held: { level: number; buffer: ArrayBuffer } | null = null;

  /** The level last asked of the shell, so a size that needs the same map asks once. */
  let askedFor = 4096;

  /** The finer map the window needs: asked of the shell whatever the hour, so it is in hand
   * before the night, and let go when the window no longer needs one. On the GPU only while the
   * sky is lit; it starts unseen there and fades in once its tiles are in (draw). */
  function wantDetail(): void {
    const level = levelFor(width, height, [4096, 8192, 16384]);
    if (level !== askedFor) {
      askedFor = level;
      if (sky?.hasDetail() === true) sky.dropDetail();
      held = null;
      fineFrom = null;
      if (level > 4096) {
        // The shell has been making sure of the maps since launch (crates/app/src/skymap.rs).
        const asked = performance.now();
        void heldSkyMap(level)
          .then((map) => {
            if (askedFor !== level || map === null) return;
            held = map;
            // For scripts/probes/sky-ahead.mjs: when the page had the finer map.
            performance.measure(`orca:night-sky map ${map.level} in hand`, { start: asked });
            wantDetail();
          })
          .catch((error: unknown) => console.warn("night sky map:", error));
      }
    }
    if (sky !== null && held !== null && !sky.hasDetail()) {
      sky.detail(held.buffer);
      fineFrom = null;
      ask();
    }
  }

  /** The dark is over: the GPU's memory goes back. The context stays, as small as it can be,
   * and the next dark builds on it again. */
  function letGo(): void {
    release = null;
    sky?.dispose();
    sky = null;
    loading = null;
    ahead = false;
    fineFrom = null;
    if (canvas !== undefined) {
      canvas.width = 1;
      canvas.height = 1;
    }
  }

  const sizes =
    typeof ResizeObserver === "function"
      ? new ResizeObserver((entries) => {
          const entry = entries[entries.length - 1]!;
          const box = entry.devicePixelContentBoxSize?.[0];
          const w = box ? box.inlineSize : Math.round(entry.contentRect.width * devicePixelRatio);
          const h = box ? box.blockSize : Math.round(entry.contentRect.height * devicePixelRatio);
          if (w === width && h === height) return;
          width = w;
          height = h;
          // The canvas is gone once the seeded stars stand in, and this can still be on its way.
          if (canvas != null) {
            canvas.width = w;
            canvas.height = h;
          }
          wantDetail();
          // A canvas given a new size is cleared: drawn again in the same frame, so it does not
          // go dark for one.
          draw();
        })
      : null;

  onMount(() => {
    if (window.matchMedia("(forced-colors: active)").matches) return;
    // The first size it is given asks for the finer map it needs (wantDetail).
    if (canvas !== undefined) sizes?.observe(canvas, { box: "device-pixel-content-box" });
    const unwatch = watchSky((now) => {
      skyState = now;
      ask();
    });
    const unready = watchDarkAhead(prepare);
    const shown = (): void => {
      if (document.hidden) forget();
      else ask();
    };
    document.addEventListener("visibilitychange", shown);
    return () => {
      unwatch();
      unready();
      document.removeEventListener("visibilitychange", shown);
      sizes?.disconnect();
      forget();
      if (pending !== 0) cancelAnimationFrame(pending);
      if (release !== null) clearTimeout(release);
      sky?.dispose();
      sky = null;
    };
  });
</script>

{#if fallback}
  <svg class="stars" aria-hidden="true" style:--rise={STAR_RISE}>
    {#each STARS as star, index (index)}
      <circle cx="{star.x}%" cy="{star.y}%" r={star.r} style:--from={star.from} style:--peak={star.peak} />
    {/each}
  </svg>
{:else}
  <canvas class="stars" aria-hidden="true" bind:this={canvas}></canvas>
{/if}

<style>
  .stars {
    /* Not inherited (styles/tokens.css): taken from the frame by name, and by every star. */
    --stars: inherit;
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    fill: var(--fg);
  }

  svg.stars > circle {
    --stars: inherit;
    opacity: calc(clamp(0, (var(--stars) - var(--from)) / var(--rise), 1) * var(--peak));
  }

  @media (forced-colors: active) {
    .stars {
      display: none;
    }
  }
</style>
