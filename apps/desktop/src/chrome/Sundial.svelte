<!-- <wtl> project: orca | file: apps/desktop/src/chrome/Sundial.svelte | author: watchthelight </wtl> -->
<!-- The sun dial in the title bar (docs/design/sun-dial.md). At rest it is a small button with a
     sun in it, where a switch between light and dark would sit. Pressed, the button grows into
     a square panel with a clock of one day on it: noon at the top, midnight at the bottom, and
     the sun on the ring at its time of day. The sun can be taken and turned round the ring, and
     the light behind the window is that time's sky on every frame (lib/livesky.ts, the same sky
     the real sun gets).

     The button and the panel are one thing. One number, `p`, runs from 0 (the button) to 1 (the
     panel) on a spring, and the plate's size, its corner, the face on it and the place of the
     sun are all read from it. Turned round half way it goes back from where it is, with the
     speed it had. The sun of the button is the sun of the ring: it is never drawn twice. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import {
    angleOf,
    coast,
    DAY_MIN,
    follow,
    FOLLOW_S,
    minutesNow,
    minutesOf,
    phaseOf,
    paintRing,
    ringColours,
    shortest,
    slowAt,
    springStep,
    sunShape,
    wrapMinutes,
  } from "../lib/dial";
  import { coverLight } from "../lib/coverlight.svelte";
  import { darkAhead, holdSky, moveSky, releaseSky, skyNow, watchSky, type SkyState } from "../lib/livesky";
  import { reducedMotion, SPRING_SMOOTH, SPRING_SNAPPY } from "../lib/motion";
  import { handBusy, nextFrame, pageMoving, sweep, walkTransitions, watchHand } from "../lib/rehearsal";
  import { sky as words } from "../strings/sky";
  import Icon from "../ui/Icon.svelte";
  import Self from "./Sundial.svelte";

  let {
    covered: coveredNow = false,
    artwork: artworkNow = false,
    rehearsal = false,
    onrehearsed = undefined,
  }: {
    /** A cover is the light behind the window, so the sky does not show and the sun rests. */
    covered?: boolean;
    /** A cover is there that could light the window: only then can the sky be hidden. */
    artwork?: boolean;
    /** This dial is the one nobody sees: it draws every state once and says when it is done
     * (see "The rehearsal" below). It moves no sky and takes no press and no key. */
    rehearsal?: boolean;
    onrehearsed?: (() => void) | undefined;
  } = $props();

  /** What the unseen dial acts out in place of what is so: a cover, a pointer on the button,
   * a sun that was moved, and the ground it is drawn on. */
  let acted = $state({ covered: false, artwork: false, apart: false, hovered: false, ground: "" });
  const covered = $derived(rehearsal ? acted.covered : coveredNow);
  const artwork = $derived(rehearsal ? acted.artwork : artworkNow);
  /** Two dials in one page: the names the unseen one gives its parts are its own. */
  const named = $derived(rehearsal ? "-rehearsal" : "");

  // The panel's own measures, in its pixels. The stylesheet below has the same numbers.
  const SIZE = 280;
  /** How far the ring stands in from the panel's edge. The style below says the same. */
  const RING_INSET = 26;
  const BUTTON = 32;
  const MIDDLE = SIZE / 2;
  /** The middle line of the ring the sun rides on. */
  const RING = 106;
  /** Where the sun is in the button: its middle, counted in the panel. */
  const REST = { x: SIZE - BUTTON / 2, y: BUTTON / 2 };
  /** The sun in the button, against the sun on the ring. */
  const SMALL = 0.7;
  const RAD = Math.PI / 180;

  const NOON = DAY_MIN / 2;

  let root = $state<HTMLElement>();
  let button = $state<HTMLButtonElement>();
  let face = $state<HTMLElement>();
  let sun = $state<HTMLElement>();

  let open = $state(false);
  /** How far the button has become the panel, 0 to 1, as drawn. */
  let p = $state(0);
  let sky = $state.raw<SkyState>(skyNow());
  /** The time of day the sun stands at on the dial. With no sky to follow and nothing held it
   * is the time of the morning whose sky is the static Sunrise (lib/dial.ts). */
  let minutes = $state(untrack(() => sky.minutes ?? sky.day.still));
  /** What moves the sun: nothing, the hand, the last of the way to where the hand left it, the
   * speed it was let go with, or a way it was sent. */
  let moving = $state<"rest" | "hand" | "settle" | "coast" | "travel">("rest");

  // The spring behind `p` may run a hair past its ends in the numbers. What is drawn does not.
  let at = 0;
  let pace = 0;
  /** Minutes of the day per second, while the sun moves by itself. */
  let speed = 0;
  /** Where a sent sun is, counted on without wrapping, where it goes and what happens there. */
  let way = 0;
  let goal = 0;
  let arrived: (() => void) | null = null;
  /** Where the hand has the sun, counted on without wrapping like `way`. The sun is not put
   * there: it follows on every frame (`follow`, lib/dial.ts). */
  let aim = 0;
  /** How much longer the sun takes to follow, for a hand nearer the middle than the ring. */
  let slow = 1;
  /** How far round the hand took hold of the sun from its middle, in degrees. */
  let grip = 0;
  /** The middle of the face in the window and how large it is drawn, read when a press
   * begins. A hand that turns the sun does not ask the page for it again: that would make the
   * page work out its styles a second time in the frame. `p` is how far the panel was open
   * then: a face that is still growing is read again. */
  let dial = { x: 0, y: 0, k: 1, p: 0 };
  let frame = 0;
  let last = 0;

  const day = $derived(sky.day);
  const ring = $derived(ringColours(day));
  /** The ring is a picture, painted when the day or the display's scale changes (lib/dial.ts). */
  let ringCanvas = $state<HTMLCanvasElement | null>(null);
  let ringScale = $state(typeof devicePixelRatio === "number" ? devicePixelRatio : 1);
  $effect(() => {
    const again = (): void => {
      ringScale = devicePixelRatio;
    };
    window.addEventListener("resize", again);
    return () => window.removeEventListener("resize", again);
  });
  $effect(() => {
    if (ringCanvas !== null) paintRing(ringCanvas, ring, SIZE - 2 * RING_INSET, ringScale);
  });
  const phase = $derived(phaseOf(day, minutes));
  /** The sun moved off what the sky would show by itself. */
  const apart = $derived(rehearsal ? acted.apart : sky.source === "hand" || moving !== "rest");
  const shape = $derived(sunShape(day.elevationAt(minutes)));
  /** What the line under the clock says: the kind of light, or why the sky does not show. */
  const light = $derived(
    covered ? words.covered : sky.source === "sunrise" && moving === "rest" ? words.rest : words.phase[phase],
  );

  const clockFormat = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });
  const clock = $derived.by(() => {
    const whole = Math.round(wrapMinutes(minutes)) % DAY_MIN;
    // Windows puts a narrow space before AM and PM that the mono face does not have.
    return clockFormat.format(new Date(2000, 0, 1, 0, whole)).replace(/\s/g, " ");
  });

  // Where the sun is drawn. On the ring the face is as large as the plate has grown, counted
  // from the corner the button sits in; the sun leaves the middle of the button and is on the
  // ring by the time the panel is three fifths open, then grows with it.
  const scale = $derived(BUTTON / SIZE + (1 - BUTTON / SIZE) * p);
  const place = $derived.by(() => {
    const angle = angleOf(minutes) * RAD;
    const onRing = {
      x: SIZE + (MIDDLE + RING * Math.sin(angle) - SIZE) * scale,
      y: (MIDDLE - RING * Math.cos(angle)) * scale,
    };
    const t = Math.min(1, p / 0.6);
    const lock = t * t * (3 - 2 * t);
    return {
      x: REST.x + (onRing.x - REST.x) * lock,
      y: REST.y + (onRing.y - REST.y) * lock,
      k: SMALL + (1 - SMALL) * p,
    };
  });

  /** A point on the face, `radius` out from the middle at an angle clockwise from the top. */
  function point(angle: number, radius: number): string {
    const a = angle * RAD;
    return `${(MIDDLE + radius * Math.sin(a)).toFixed(2)} ${(MIDDLE - radius * Math.cos(a)).toFixed(2)}`;
  }

  /** The part of the face the sun is under the horizon in, on a real day: from sunset round
   * through midnight to sunrise. */
  const night = $derived.by(() => {
    if (!day.real || day.rise === null || day.set === null) return null;
    const from = angleOf(day.set);
    const to = angleOf(day.rise);
    const span = (to - from + 360) % 360;
    return {
      shade: `M${point(from, 98)}A98 98 0 ${span > 180 ? 1 : 0} 1 ${point(to, 98)}Z`,
      marks: [from, to].map((angle) => `M${point(angle, 95)}L${point(angle, 117)}`).join(""),
    };
  });

  function run(): void {
    if (frame !== 0) return;
    last = 0;
    frame = requestAnimationFrame(step);
  }

  function step(now: number): void {
    frame = 0;
    const dt = last === 0 ? 1 / 60 : Math.min(0.05, (now - last) / 1000);
    last = now;
    let busy = false;

    const target = open ? 1 : 0;
    if (at !== target || pace !== 0) {
      [at, pace] = springStep(open ? SPRING_SMOOTH : SPRING_SNAPPY, at, pace, target, dt);
      if (Math.abs(at - target) < 0.0005 && Math.abs(pace) < 0.01) {
        at = target;
        pace = 0;
      } else busy = true;
      p = Math.min(1, Math.max(0, at));
    }

    if (moving === "hand" || moving === "settle") {
      const go = follow(aim - way, dt, slow);
      way = go === aim - way ? aim : way + go;
      if (go !== 0) turn(go);
      if (way !== aim) busy = true;
      else if (moving === "settle") rest();
    } else if (moving === "coast") {
      const [travel, left] = coast(speed, dt);
      speed = left;
      turn(travel);
      // Under two degrees a second, four pixels of the ring, nothing is seen to move any more.
      if (Math.abs(speed) < 8) rest();
      else busy = true;
    } else if (moving === "travel") {
      const before = way;
      [way, speed] = springStep(SPRING_SMOOTH, way, speed, goal, dt);
      if (Math.abs(way - goal) < 0.2 && Math.abs(speed) < 4) way = goal;
      turn(way - before);
      if (way === goal) arrive();
      else busy = true;
    }

    if (busy) frame = requestAnimationFrame(step);
  }

  /** Moves the sun on by some minutes of the day, and the sky with it. */
  function turn(by: number): void {
    minutes = wrapMinutes(minutes + by);
    moveSky(minutes);
  }

  /** The sun stops where it is, and the sky stays at that time. */
  function rest(): void {
    moving = "rest";
    speed = 0;
    holdSky(minutes);
  }

  function arrive(): void {
    const then = arrived;
    arrived = null;
    speed = 0;
    if (then === null) rest();
    else {
      moving = "rest";
      then();
    }
  }

  /** Sends the sun the shorter way round to a time of day. `then` runs when it is there;
   * without one the sky is held at that time. */
  function send(to: number, then: (() => void) | null = null): void {
    arrived = then;
    if (reducedMotion()) {
      minutes = wrapMinutes(to);
      moveSky(minutes);
      arrive();
      return;
    }
    // A sun that was already moving keeps its speed and bends toward the new place.
    if (moving !== "coast" && moving !== "travel") speed = 0;
    way = minutes;
    goal = minutes + shortest(minutes, to);
    moving = "travel";
    run();
  }

  /** Reads where the face is in the window. Once for a press, not for every move after it. */
  function measure(): boolean {
    if (face === undefined) return false;
    const box = face.getBoundingClientRect();
    dial = { x: box.left + box.width / 2, y: box.top + box.height / 2, k: SIZE / box.width, p };
    return true;
  }

  /** Where the pointer is on the dial as it was last measured, in degrees clockwise from the
   * top. Null in the very middle, where a hair's breadth would be half a day. */
  function angleAt(event: PointerEvent): { angle: number; radius: number } | null {
    const dx = event.clientX - dial.x;
    const dy = event.clientY - dial.y;
    const radius = Math.hypot(dx, dy) * dial.k;
    if (radius < 14) return null;
    return { angle: Math.atan2(dx, -dy) / RAD, radius };
  }

  function take(event: PointerEvent): void {
    if (event.button !== 0 || !open || covered || !measure()) return;
    const here = angleAt(event);
    if (here === null) return;
    event.preventDefault();
    event.stopPropagation();
    sun?.setPointerCapture(event.pointerId);
    sun?.focus({ preventScroll: true });
    arrived = null;
    speed = 0;
    moving = "hand";
    grip = here.angle - angleOf(minutes);
    way = minutes;
    aim = minutes;
    slow = 1;
  }

  /** The hand moved: where it has the sun now. The sun goes there on the frames that follow
   * (`step`), so the sky changes once a frame however often the pointer reports. */
  function drag(event: PointerEvent): void {
    if (moving !== "hand") return;
    if (p !== dial.p) measure();
    const here = angleAt(event);
    if (here === null) return;
    aim += shortest(aim, minutesOf(here.angle - grip));
    slow = slowAt(here.radius, RING);
    if (reducedMotion()) {
      // With less motion asked for the sun is where the hand is, with no way between.
      const by = aim - way;
      way = aim;
      if (by !== 0) turn(by);
    } else run();
  }

  function letGo(): void {
    if (moving !== "hand") return;
    // The speed the sun has on its way to the hand, in minutes of the day per second: at a
    // steady turn it is the hand's own.
    const thrown = (aim - way) / (FOLLOW_S * slow);
    // Slower than 10 degrees a second it was put down, not thrown: the sun goes the rest of
    // the way to where the hand left it and stays. Never faster than twice round in a second.
    if (Math.abs(thrown) < 40 || reducedMotion()) {
      moving = "settle";
      run();
    } else {
      speed = Math.max(-2 * DAY_MIN, Math.min(2 * DAY_MIN, thrown));
      moving = "coast";
      run();
    }
  }

  /** A press on the ring away from the sun sends the sun there. */
  function pressRing(event: PointerEvent): void {
    if (event.button !== 0 || !open || covered || !measure()) return;
    const here = angleAt(event);
    if (here === null || here.radius < 90 || here.radius > 122) return;
    event.preventDefault();
    send(minutesOf(here.angle));
  }

  function key(event: KeyboardEvent): void {
    if (covered) return;
    const by =
      event.key === "ArrowRight" || event.key === "ArrowUp"
        ? 10
        : event.key === "ArrowLeft" || event.key === "ArrowDown"
          ? -10
          : event.key === "PageUp"
            ? 60
            : event.key === "PageDown"
              ? -60
              : null;
    if (by !== null) {
      event.preventDefault();
      // A key that is held sends the sun on from where it was last sent to.
      const from = moving === "travel" ? wrapMinutes(goal) : minutes;
      send(wrapMinutes(Math.round((from + by) / 10) * 10));
    } else if (event.key === "Home" || event.key === "End") {
      event.preventDefault();
      send(event.key === "Home" ? NOON : 0);
    }
  }

  /** Gives the sun back: it goes to where the real sun is, or to where it rests for the static
   * Sunrise, and the sky is let go there. */
  function giveBack(): void {
    send(sky.follows ? minutesNow(new Date()) : day.still, releaseSky);
    sun?.focus({ preventScroll: true });
  }

  function show(wanted: boolean): void {
    if (open === wanted) return;
    if (wanted) interrupt();
    if (wanted && !rehearsal) darkAhead();
    open = wanted;
    if (reducedMotion()) {
      at = wanted ? 1 : 0;
      pace = 0;
      p = at;
    } else run();
    if (wanted) {
      // The panel takes the keyboard once it can: the arrow keys turn the sun at once.
      void tick().then(() => {
        if (open) sun?.focus({ preventScroll: true });
      });
    } else if (root?.contains(document.activeElement) === true) {
      // What had the keyboard inside the panel goes inert, so the button takes it back.
      button?.focus({ preventScroll: true });
    }
  }

  // A cover that comes while the sun is under way puts it down where it is: the sky is no
  // longer what shows.
  $effect(() => {
    if (covered) {
      untrack(() => {
        arrived = null;
        if (moving !== "rest") rest();
      });
    }
  });

  // The rehearsal.
  //
  // The first time the browser draws something in a new way, its graphics process builds a
  // program for it and waits: on a browser profile that never drew the dial, the opening stood
  // still for up to 29 ms seven or eight times, and the first turn of the sun through dusk
  // for 50 (docs/design/sun-dial-frames.md). The programs are kept from then on. So a second
  // dial is put in the same place, all but perfectly clear (`.sundial__rehearsal`), and goes
  // through everything this one can draw: both grounds, the way open and shut on each, the
  // crossing between them, the sun at every hour, a cover, the two buttons. It runs once after
  // the window has come to rest and again when the display's scale changes, steps back while a
  // hand is busy, and is gone the moment this dial is pressed.

  /** The unseen dial is there and at work. */
  let rehearsing = $state(false);
  /** The scale of the display the last finished rehearsal was drawn for. 0: none yet. */
  let rehearsedAt = $state(0);
  let waitTimer = 0;
  /** The page has been as it is since then: a rehearsal waits a moment after the start. */
  let waitingSince = 0;

  /** How many frames one way open or shut is walked in, and a crossing between two states. */
  const WAY_STEPS = 96;
  const CROSS_STEPS = 24;
  /** How long after the page came, at the least, and how long a rehearsal waits for the page
   * to stand still before it goes ahead beside whatever still moves. */
  const REHEARSE_AFTER = 1200;
  const REHEARSE_ANYWAY = 30_000;

  function plan(): void {
    if (rehearsal || typeof window === "undefined") return;
    window.clearTimeout(waitTimer);
    waitingSince = performance.now();
    const look = (): void => {
      if (rehearsing || rehearsedAt === devicePixelRatio) return;
      const waited = performance.now() - waitingSince;
      const still =
        document.visibilityState === "visible" &&
        !open &&
        p === 0 &&
        moving === "rest" &&
        !handBusy(500) &&
        (waited > REHEARSE_ANYWAY || !pageMoving());
      if (waited >= REHEARSE_AFTER && still) {
        // The same quiet moment serves the night sky, which has a context and maps to make.
        darkAhead();
        rehearsing = true;
      }
      else waitTimer = window.setTimeout(look, 250);
    };
    waitTimer = window.setTimeout(look, REHEARSE_AFTER);
  }

  /** This dial is wanted: the unseen one goes at once, and comes back when all is quiet. */
  function interrupt(): void {
    if (!rehearsing) return;
    rehearsing = false;
    plan();
  }

  /** What the unseen dial does, a frame for every state. */
  async function rehearse(alive: () => boolean): Promise<boolean> {
    const shown = async (): Promise<void> => {
      await nextFrame();
      // A hand that is busy gets every frame for itself.
      while (alive() && handBusy(300)) await new Promise((done) => window.setTimeout(done, 100));
    };
    const cross = async (): Promise<void> => {
      if (root !== undefined) await walkTransitions(root, CROSS_STEPS, shown);
    };
    const way = async (to: 0 | 1): Promise<void> => {
      open = to === 1;
      for (const here of sweep(1 - to, to, WAY_STEPS)) {
        p = here;
        await shown();
        if (!alive()) return;
      }
    };
    const from = minutes;
    // Open on the solid ground, across to the glass one and shut there; then the same from the
    // other side. Every way and every crossing is drawn on both.
    for (const [first, second] of [
      ["solid", "glass"],
      ["glass", "solid"],
    ] as const) {
      acted.ground = first;
      await cross();
      acted.hovered = true;
      await way(1);
      // The sun once round the day: its rays, its crescent, the clock.
      for (const hour of sweep(0, 24, 24)) {
        minutes = wrapMinutes(from + hour * 60);
        await shown();
        if (!alive()) return false;
      }
      acted.hovered = false;
      acted.apart = true;
      await cross();
      acted.artwork = true;
      await cross();
      acted.covered = true;
      await cross();
      acted.ground = second;
      await cross();
      acted.covered = false;
      acted.artwork = false;
      acted.apart = false;
      await cross();
      await way(0);
      if (!alive()) return false;
    }
    return alive();
  }

  onMount(() => {
    if (rehearsal) {
      let live = true;
      void rehearse(() => live).then((done) => {
        if (done) onrehearsed?.();
      });
      return () => {
        live = false;
      };
    }
    watchHand();
    plan();
    const rescale = (): void => {
      if (rehearsedAt !== 0 && rehearsedAt !== devicePixelRatio && !rehearsing) plan();
    };
    window.addEventListener("resize", rescale);
    const unwatch = watchSky((state) => {
      sky = state;
      if (moving === "rest") minutes = state.minutes ?? state.day.still;
    });
    const outside = (event: PointerEvent): void => {
      if (open && root !== undefined && !event.composedPath().includes(root)) show(false);
    };
    window.addEventListener("pointerdown", outside, true);
    return () => {
      unwatch();
      window.clearTimeout(waitTimer);
      window.removeEventListener("resize", rescale);
      window.removeEventListener("pointerdown", outside, true);
      cancelAnimationFrame(frame);
      // A sun that was still under way is put down where it is.
      if (moving !== "rest") holdSky(minutes);
    };
  });
</script>

<!-- The bar is the handle the window is moved by. The dial is not: a press in it turns the sun. -->
<span
  class="sundial"
  bind:this={root}
  class:ground-solid={acted.ground === "solid"}
  class:ground-glass={acted.ground === "glass"}
  data-open={open}
  data-covered={covered}
  data-moving={moving}
  data-hovered={acted.hovered}
  data-rehearsed={rehearsal ? undefined : rehearsedAt !== 0}
  data-tauri-drag-region="false"
  inert={rehearsal}
  aria-hidden={rehearsal ? "true" : undefined}
  style:--p={p}
  onkeydown={(event) => {
    if (event.key === "Escape" && open) {
      event.stopPropagation();
      show(false);
      button?.focus();
    }
  }}
  onfocusout={(event) => {
    const next = event.relatedTarget;
    if (open && next instanceof Node && root !== undefined && !root.contains(next)) show(false);
  }}
  role="presentation"
>
  <div
    class="sundial__panel"
    id="sundial-panel{named}"
    role="group"
    aria-label={words.dial}
    inert={!open}
  >
    <div class="sundial__plate surface corner"></div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="sundial__face" bind:this={face} onpointerdown={pressRing}>
      <canvas class="sundial__ring" bind:this={ringCanvas} aria-hidden="true"></canvas>
      <svg class="sundial__marks" viewBox="0 0 {SIZE} {SIZE}" aria-hidden="true">
        {#if night !== null}
          <path class="sundial__night" d={night.shade} />
        {/if}
        <circle class="sundial__edge" cx={MIDDLE} cy={MIDDLE} r="114" />
        <circle class="sundial__edge" cx={MIDDLE} cy={MIDDLE} r="98" />
        {#each { length: 24 } as _, hour (hour)}
          <path
            class="sundial__hour"
            class:sundial__hour--quarter={hour % 6 === 0}
            d="M{point(hour * 15, hour % 6 === 0 ? 80 : 83)}L{point(hour * 15, 87)}"
          />
        {/each}
        {#if night !== null}
          <path class="sundial__horizon" d={night.marks} />
        {/if}
      </svg>
      <div class="sundial__read">
        <span class="sundial__clock">{clock}</span>
        <span class="sundial__phase">{light}</span>
        <!-- The one switch between the sky and the cover of the track that plays, named by what
             the next press does. There only while there is a cover to light the window: with
             none, the sky cannot be hidden. The same choice as in Settings. It stands right
             under the kind of light, in one place for both of its names, so a press never moves
             it from under the pointer. -->
        <button
          class="button button--line corner sundial__toggle"
          type="button"
          data-shown={artwork || covered}
          tabindex={artwork || covered ? 0 : -1}
          aria-hidden={!(artwork || covered)}
          onclick={() => coverLight.set(!covered)}
        >
          {covered ? words.show : words.hide}
        </button>
        <!-- The sun's own way back, once it was moved off the sky the window would show. Under
             the switch, or in its place where there is none. -->
        <button
          class="button button--quiet corner sundial__back"
          type="button"
          data-shown={apart && !covered}
          tabindex={apart && !covered ? 0 : -1}
          aria-hidden={!(apart && !covered)}
          onclick={giveBack}
        >
          {sky.follows ? words.follow : words.sunrise}
        </button>
      </div>
    </div>
    <div
      class="sundial__sun"
      bind:this={sun}
      role="slider"
      tabindex="0"
      aria-label={words.sun}
      aria-orientation="horizontal"
      aria-valuemin="0"
      aria-valuemax={DAY_MIN - 1}
      aria-valuenow={Math.round(minutes) % DAY_MIN}
      aria-valuetext="{clock}, {light}"
      aria-disabled={covered}
      style:translate="{place.x}px {place.y}px"
      style:scale={place.k}
      onpointerdown={take}
      onpointermove={drag}
      onpointerup={letGo}
      onpointercancel={letGo}
      onkeydown={key}
    >
      <svg viewBox="-22 -22 44 44" aria-hidden="true">
        <mask id="sundial-bite{named}" maskUnits="userSpaceOnUse" x="-22" y="-22" width="44" height="44">
          <rect x="-22" y="-22" width="44" height="44" fill="white" />
          <circle cx="4" cy="-3.5" r="6" fill="black" />
        </mask>
        <circle class="sundial__halo" r="10" />
        <!-- The crescent is always there; the rest of the disc fades out over it as the sun goes
             under. A bite that slid in from the edge only nicked it at dusk, and read as a sun
             cut off by its frame (2026-12-15). -->
        <circle r="6.5" fill="currentColor" mask="url(#sundial-bite{named})" />
        <circle r="6.5" fill="currentColor" opacity={1 - shape.moon} />
        <g
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          opacity={shape.rays}
          transform="scale({0.82 + 0.18 * shape.rays})"
        >
          {#each { length: 8 } as _, ray (ray)}
            <path d="M0 -9.5V-12" transform="rotate({ray * 45})" />
          {/each}
        </g>
      </svg>
    </div>
  </div>
  <button
    class="sundial__button corner"
    bind:this={button}
    type="button"
    aria-label={open ? words.close : words.dial}
    title={open ? words.close : words.dial}
    aria-expanded={open}
    aria-controls="sundial-panel{named}"
    onpointerenter={() => {
      if (!rehearsal) darkAhead();
    }}
    onclick={() => show(!open)}
  >
    <Icon name="x" />
  </button>
  <!-- After the button, so that the button is not drawn over a layer of its own: over one it
       was drawn again a little differently for as long as the unseen dial worked. -->
  {#if rehearsing}
    <span class="sundial__rehearsal">
      <Self
        rehearsal
        onrehearsed={() => {
          rehearsedAt = devicePixelRatio;
          rehearsing = false;
        }}
      />
    </span>
  {/if}
</span>

<style>
  /* The slot in the bar: the size of the button, whatever the panel does over it. */
  .sundial {
    --p: 0;
    --size: 280px;
    /* How large the plate is drawn: the button's 32 pixels at rest, its own size when open. */
    --grown: calc(32 / 280 + (1 - 32 / 280) * var(--p));
    position: relative;
    flex: none;
    width: 32px;
    height: 32px;
  }

  /* The dial nobody sees (the rehearsal, in the script above): in the same place, and so
     nearly clear that it changes no point of the window. It is a layer of its own, so what is
     in it is drawn as it would be seen, and only the layer is laid down clear. Under one part
     in 2500 the browser would not draw it at all. */
  .sundial__rehearsal {
    position: absolute;
    inset: 0;
    opacity: 0.001;
    will-change: opacity;
    pointer-events: none;
  }

  /* The two kinds of ground the unseen dial is drawn on, whatever the sky is: one of its own
     colour, and one of glass that the blurred window shows through, as at night and over
     artwork (styles/tokens.css, --panel and --panel-blur). What counts is the kind, solid or
     see-through, blurred or not: nobody sees the colour. */
  .sundial.ground-solid {
    --panel: #fff8e4;
    --panel-blur: none;
  }

  .sundial.ground-glass {
    --panel: rgb(20 20 40 / 0.5);
    --panel-blur: blur(16px);
  }

  /* The button stays where it is and takes the press, open or closed. Open, it is the corner
     of the panel that closes it, and the mark for that comes in as the sun leaves. */
  .sundial__button {
    --r: var(--r-row);
    /* The corner the button shares with the plate has the plate's own curve at every moment
       of the way (see the plate below), so the ground under a pointer lies in the panel's
       corner exactly. The two corners that come to lie on the plate's straight edges lose
       their rounding as the panel opens, so the ground meets the edge flat and leaves no
       sliver of the plate between them. The fourth, inside the plate, stays round. */
    --r-shared: calc(8px + 4px * var(--p));
    --r-edge: calc(var(--r) * (1 - var(--p)));
    --k: 1;
    border-radius: calc(var(--r-edge) * var(--k)) calc(var(--r-shared) * var(--k)) calc(var(--r-edge) * var(--k))
      calc(var(--r) * var(--k));
    position: relative;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg-soft);
    transition: background-color var(--t-press) var(--ease);
  }

  .sundial__button:hover,
  .sundial[data-hovered="true"] > .sundial__button {
    background: var(--wash);
  }

  .sundial__button:active {
    background: var(--wash-strong);
  }

  @supports (corner-shape: superellipse(1.7)) {
    .sundial__button {
      --k: var(--corner-scale);
    }
  }

  .sundial__button > :global(.icon) {
    opacity: clamp(0, calc((var(--p) - 0.6) * 2.5), 1);
  }

  /* The panel's own square, hung from the corner the button is in. It takes no press until it
     is open. */
  .sundial__panel {
    position: absolute;
    top: 0;
    right: 0;
    width: var(--size);
    height: var(--size);
    pointer-events: none;
  }

  .sundial[data-open="true"] > .sundial__panel {
    pointer-events: auto;
  }

  /* The plate is the panel's ground, drawn at the size of the button and grown from that
     corner. Its corner is kept at a design radius while it grows: 8 pixels as the button, 12
     as the panel. It is not there at all at rest, where the button has no ground. The colours
     under it are the foreground's, which turn when the sky goes dark; they cross here over a
     moment instead of in one frame, and the ink on them changes halfway (styles/base.css). */
  .sundial__plate {
    --r: calc((8px + 4px * var(--p)) / var(--grown));
    position: absolute;
    inset: 0;
    transform-origin: 100% 0;
    transform: scale(var(--grown));
    opacity: clamp(0, calc(var(--p) * 5), 1);
    transition:
      background-color var(--t-state) var(--ease-ambient),
      border-color var(--t-state) var(--ease-ambient),
      box-shadow var(--t-state) var(--ease-ambient),
      backdrop-filter var(--t-state) var(--ease-ambient);
  }

  /* The face grows with the plate, as if printed on it, and comes up once the plate is large
     enough to read it on. */
  .sundial__face {
    position: absolute;
    inset: 0;
    transform-origin: 100% 0;
    transform: scale(var(--grown));
    opacity: clamp(0, calc((var(--p) - 0.3) * 2), 1);
  }

  /* The ring: every hour in the colour its sky has. */
  .sundial__ring {
    position: absolute;
    top: 26px;
    left: 26px;
    width: calc(100% - 52px);
    height: calc(100% - 52px);
    /* A canvas is cut off at its own box unless it is told otherwise, and nothing of this one
       is outside it. The cut cost a program of its own on the frame the panel came to rest,
       where the box does not lie on whole pixels: 17 to 22 ms the first time
       (docs/design/sun-dial-frames.md, "The rehearsal"). */
    overflow: visible;
  }

  .sundial__marks {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    fill: none;
    stroke-linecap: round;
    pointer-events: none;
  }

  .sundial__edge {
    stroke: var(--rule);
    stroke-width: 1;
  }

  .sundial__hour {
    stroke: var(--rule);
    stroke-width: 1;
  }

  .sundial__hour--quarter {
    stroke: var(--fg-soft);
    stroke-width: 1.5;
  }

  .sundial__night {
    fill: var(--wash-strong);
  }

  .sundial__horizon {
    stroke: var(--fg);
    stroke-width: 1.5;
  }

  .sundial__read {
    position: absolute;
    left: 50%;
    /* Clock, kind of light, the sky's switch and the sun's way back. The four together stand
       clear of the ring's marks: the hour marks end 80 pixels from the middle, and no corner of
       the four comes nearer to them than 5 (`scripts/motion/sun-dial.mjs read`). The way back
       keeps its place while hidden, so nothing moves when it comes. */
    top: 84px;
    translate: -50% 0;
    display: grid;
    justify-items: center;
    gap: 2px;
    white-space: nowrap;
  }

  .sundial__clock {
    font: var(--text-heading);
    font-variant-numeric: tabular-nums;
  }

  .sundial__phase {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  /* Both buttons are lower than a button elsewhere, so that two of them fit inside the ring. */
  .sundial__back {
    height: 28px;
    margin-top: var(--s1);
    font: var(--text-meta);
    opacity: 0;
    visibility: hidden;
    transition:
      opacity var(--t-exit) var(--ease-exit),
      visibility 0s linear var(--t-exit),
      background-color var(--t-press) var(--ease);
  }

  .sundial__back[data-shown="true"] {
    opacity: 1;
    visibility: visible;
    transition:
      opacity var(--t-enter) var(--ease-enter),
      visibility 0s,
      background-color var(--t-press) var(--ease);
  }

  /* Under the switch the way back stands a little closer. */
  .sundial__toggle[data-shown="true"] + .sundial__back {
    margin-top: 2px;
  }

  /* The switch between the sky and the cover: under the kind of light, shown the same way as
     the sun's way back, and there only while a cover could light the window. Without one it
     takes no room, and the way back stands where it would. */
  .sundial__toggle {
    position: absolute;
    top: 46px;
    left: 50%;
    translate: -50% 0;
    height: 28px;
    padding: 0 var(--s3);
    font: var(--text-meta);
    font-weight: 600;
    opacity: 0;
    visibility: hidden;
    transition:
      opacity var(--t-exit) var(--ease-exit),
      visibility 0s linear var(--t-exit),
      background-color var(--t-press) var(--ease);
  }

  .sundial__toggle[data-shown="true"] {
    position: relative;
    top: 0;
    left: 0;
    translate: none;
    margin-top: var(--s1);
    opacity: 1;
    visibility: visible;
    transition:
      opacity var(--t-enter) var(--ease-enter),
      visibility 0s,
      background-color var(--t-press) var(--ease);
  }

  /* The sun. One element for the button's sun and the ring's: script puts it where it is
     (`translate`, `scale`), and its box is the 44 pixels a hand needs to take it. */
  .sundial__sun {
    position: absolute;
    left: -22px;
    top: -22px;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    color: color-mix(in oklab, var(--fg-soft), var(--fg) calc(var(--p) * 100%));
    touch-action: none;
    cursor: grab;
  }

  .sundial:has(> .sundial__button:hover) > .sundial__panel > .sundial__sun,
  .sundial[data-hovered="true"] > .sundial__panel > .sundial__sun,
  .sundial[data-open="true"] > .sundial__panel > .sundial__sun {
    color: var(--fg);
  }

  .sundial[data-moving="hand"] > .sundial__panel > .sundial__sun {
    cursor: grabbing;
  }

  /* Behind a cover the sky does not show: the sun and the ring stand back, and the sun is not
     to be taken. */
  .sundial[data-covered="true"] > .sundial__panel > .sundial__sun {
    opacity: 0.45;
    cursor: default;
  }

  .sundial[data-covered="true"] > .sundial__panel > .sundial__face > .sundial__ring {
    opacity: 0.45;
  }

  .sundial__sun:focus-visible {
    outline-offset: -4px;
  }

  .sundial__sun > svg {
    display: block;
    width: 44px;
    height: 44px;
    overflow: visible;
  }

  /* A little of the panel's ground round the sun, so its rays stand clear of the ring. */
  .sundial__halo {
    fill: var(--panel);
    opacity: clamp(0, calc((var(--p) - 0.5) * 2), 0.9);
  }

  @media (prefers-reduced-motion: reduce) {
    .sundial__button,
    .sundial__plate,
    .sundial__back,
    .sundial__back[data-shown="true"],
    .sundial__toggle,
    .sundial__toggle[data-shown="true"] {
      transition: none;
    }
  }

  @media (forced-colors: active) {
    .sundial__ring {
      forced-color-adjust: none;
    }
  }
</style>
