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
  import { skyNow, watchSky, type SkyState } from "../lib/livesky";
  import { reducedMotion } from "../lib/motion";
  import { NightSky, type SkyFrame } from "../lib/nightsky";
  import { skyLevel } from "../lib/skyfetch";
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

  function draw(): void {
    forget();
    if (document.hidden || coveredNow || fallback || canvas === undefined || width === 0) return;
    const frame = frameNow(new Date());
    if (frame === null) {
      if (sky !== null) {
        sky.draw({ horizon: [1, 0, 0, 0, 1, 0, 0, 0, 1], stars: 0, glow: 0 }, devicePixelRatio);
        release ??= setTimeout(letGo, KEEP_MS);
      }
      return;
    }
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
    const began = performance.now();
    sky.draw(frame, devicePixelRatio);
    // For scripts/probes/night-sky.mjs, which watches for it: how long each draw held the page's
    // thread. Only the last is kept, so a night of draws does not pile up.
    performance.clearMeasures("orca:night-sky draw");
    performance.measure("orca:night-sky draw", { start: began });
    if (frame.turning) next = setTimeout(ask, reducedMotion() ? 60_000 : redrawMs(width, height));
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

  /** The level of the Milky Way being fetched or held, so a level is asked for once. */
  let detailLevel = 4096;

  /** The finer levels of the Milky Way, for windows that need more than the 4096 that ships:
   * fetched whole from Orca's service once and kept (lib/skyfetch.ts). In development a folder
   * can stand in for the service (docs/design/milky-way.md). */
  function wantDetail(): void {
    if (sky === null) return;
    const level = levelFor(width, height, [4096, 8192, 16384]);
    if (level === detailLevel) return;
    detailLevel = level;
    if (level === 4096) {
      sky.dropDetail();
      return;
    }
    const made = sky;
    const began = performance.now();
    const folder = import.meta.env.DEV ? localStorage.getItem("orca.dev.skyTiles") : null;
    const coming =
      folder !== null
        ? fetch(`/@fs/${folder}/glow-${level / 1024}k.bin`).then((answer) =>
            answer.ok ? answer.arrayBuffer() : Promise.reject(new Error(String(answer.status))),
          )
        : skyLevel(level);
    void coming
      .then((buffer) => {
        if (sky === made && detailLevel === level) {
          made.detail(buffer);
          // For scripts/probes/night-sky.mjs: how long the finer map took to come in.
          performance.measure(`orca:night-sky detail ${level}`, { start: began });
          ask();
        }
      })
      .catch((error: unknown) => {
        // The sky stays at the level that ships; the next change of size asks again.
        if (detailLevel === level) detailLevel = 4096;
        console.warn("night sky detail:", error);
      });
  }

  /** The dark is over: the GPU's memory goes back. The context stays, as small as it can be,
   * and the next dark builds on it again. */
  function letGo(): void {
    release = null;
    sky?.dispose();
    sky = null;
    loading = null;
    detailLevel = 4096;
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
          const level = levelFor(width, height, [4096, 8192, 16384]);
          width = w;
          height = h;
          if (canvas !== undefined) {
            canvas.width = w;
            canvas.height = h;
          }
          if (sky !== null && levelFor(w, h, [4096, 8192, 16384]) !== level) wantDetail();
          // A canvas given a new size is cleared: drawn again in the same frame, so it does not
          // go dark for one.
          draw();
        })
      : null;

  onMount(() => {
    if (window.matchMedia("(forced-colors: active)").matches) return;
    if (canvas !== undefined) sizes?.observe(canvas, { box: "device-pixel-content-box" });
    const unwatch = watchSky((now) => {
      skyState = now;
      ask();
    });
    const shown = (): void => {
      if (document.hidden) forget();
      else ask();
    };
    document.addEventListener("visibilitychange", shown);
    return () => {
      unwatch();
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
