// <wtl> project: orca | file: apps/desktop/src/lib/dial.ts | author: watchthelight </wtl>
// The arithmetic of the sun dial in the title bar (chrome/Sundial.svelte,
// docs/design/sun-dial.md). The dial is a clock of one day: noon at the top, midnight at the
// bottom, the hours running clockwise. Where the sun stands on it is a time of day, and the
// sky for that time is the live sky's own (lib/sky.ts) at the elevation the sun has then.
//
// Nothing here touches the page. The component does the drawing and lib/livesky.ts the sky.

import type { Spring } from "./motion";
import { mixColour, skyAt, SUNRISE_ELEVATION } from "./sky";
import { sunPosition } from "./sun";

/** The minutes of a day, which is once round the dial. */
export const DAY_MIN = 1440;
/** Minutes of the day to one degree of the dial. */
const MIN_PER_DEG = 4;
const RAD = Math.PI / 180;

/** A time of day brought into one day: 0 up to, not including, 1440. */
export function wrapMinutes(minutes: number): number {
  return ((minutes % DAY_MIN) + DAY_MIN) % DAY_MIN;
}

/** Where a time of day is on the dial, in degrees clockwise from the top. Noon is 0. */
export function angleOf(minutes: number): number {
  return wrapMinutes(minutes - DAY_MIN / 2) / MIN_PER_DEG;
}

/** The time of day at a place on the dial, given in degrees clockwise from the top. */
export function minutesOf(angle: number): number {
  return wrapMinutes(angle * MIN_PER_DEG + DAY_MIN / 2);
}

/** The shorter way round from one time to another, in minutes: from -720 up to 720. */
export function shortest(from: number, to: number): number {
  const ahead = wrapMinutes(to - from);
  return ahead > DAY_MIN / 2 ? ahead - DAY_MIN : ahead;
}

/** The time of day on this computer's clock, in minutes after midnight, with its seconds. */
export function minutesNow(now: Date): number {
  return now.getHours() * 60 + now.getMinutes() + now.getSeconds() / 60;
}

/** One day of the sun, as the dial shows it. */
export interface Day {
  /** True for the day of a real place. False for the even day used when no place is set. */
  real: boolean;
  /** The sun's elevation in degrees at a time of day. */
  elevationAt(minutes: number): number;
  /** When the sun comes over the horizon, in minutes after midnight. Null where it does not. */
  rise: number | null;
  /** When it goes under. Null where it does not. */
  set: number | null;
  /** The time of the morning at which the sky is the static Sunrise, colour for colour: where
   * the sun rests on the dial while Sunrise shows. Noon on a day the sun never stands so high
   * or so low. */
  still: number;
}

/** The latitude of the even day. At an equinox the sun stands 50 degrees high at noon there,
 * which is where the live sky is at its brightest (lib/sky.ts). */
const EVEN_LATITUDE = 40;

/**
 * The even day: an equinox at 40 degrees north, with the sun up at six, highest at noon and
 * down at six in the evening. It is what the dial turns through when no place is set. It is
 * a model, so the dial marks no sunrise or sunset on it.
 */
export const EVEN_DAY: Day = {
  real: false,
  elevationAt(minutes) {
    const hourAngle = ((wrapMinutes(minutes) - DAY_MIN / 2) / MIN_PER_DEG) * RAD;
    return Math.asin(Math.cos(EVEN_LATITUDE * RAD) * Math.cos(hourAngle)) / RAD;
  },
  rise: 360,
  set: 1080,
  still:
    DAY_MIN / 2 -
    (Math.acos(Math.sin(SUNRISE_ELEVATION * RAD) / Math.cos(EVEN_LATITUDE * RAD)) / RAD) * MIN_PER_DEG,
};

/**
 * The day the dial shows: today at the listener's place when one is set, by this computer's
 * clock, and the even day otherwise.
 */
export function dayOf(place: { lat: number; lon: number } | null, today: Date): Day {
  if (place === null) return EVEN_DAY;
  const year = today.getFullYear();
  const month = today.getMonth();
  const date = today.getDate();
  const elevationAt = (minutes: number): number =>
    // The clock's own time that day, so an hour the clock skips or repeats falls where the
    // clock puts it.
    sunPosition(new Date(year, month, date, 0, 0, 0, Math.round(wrapMinutes(minutes) * 60_000)), place.lat, place.lon)
      .elevation;
  let rise: number | null = null;
  let set: number | null = null;
  let still: number | null = null;
  let before = elevationAt(0);
  for (let minute = 1; minute <= DAY_MIN; minute += 1) {
    const here = elevationAt(minute);
    if (before < 0 !== here < 0) {
      // Within one minute the sun's path is as good as straight.
      const crossing = minute - 1 + before / (before - here);
      if (here >= 0) rise ??= wrapMinutes(crossing);
      else set ??= wrapMinutes(crossing);
    }
    if (before < SUNRISE_ELEVATION && here >= SUNRISE_ELEVATION) {
      still ??= wrapMinutes(minute - 1 + (SUNRISE_ELEVATION - before) / (here - before));
    }
    before = here;
  }
  return { real: true, elevationAt, rise, set, still: still ?? DAY_MIN / 2 };
}

/** How many colours the ring is drawn from: one every 5 degrees, 20 minutes of the day. */
const RING_STOPS = 72;

/**
 * The colours of the dial's ring: at every place on it, the colour the sky has at that time of
 * day, from the top clockwise and back to the top.
 */
export function ringColours(day: Day): string[] {
  const colours: string[] = [];
  for (let i = 0; i <= RING_STOPS; i += 1) {
    colours.push(skyAt(day.elevationAt(minutesOf((i * 360) / RING_STOPS))).backing);
  }
  return colours;
}

/** How wide the ring's band is, in CSS pixels, and over how much of that its inner edge fades in. */
const RING_BAND = 16;
const RING_SOFT = 0.5;
/** How finely the rim's thinning out is drawn across its one pixel. */
const RIM_STEPS = 8;
/** Colours painted between two of the ring's colours, so that the mix between them is Oklab's. */
const RING_BETWEEN = 8;

/**
 * Paints the ring into a canvas `side` CSS pixels wide, at `scale` device pixels to one.
 *
 * It is painted here, by the processor, and shown as a picture. It was a CSS `conic-gradient`
 * of 73 colours under a radial mask, which the graphics card draws with three programs of its
 * own that have to be compiled the first time: 125, 97 and 77 ms on a browser profile that had
 * never opened the dial, during which the panel stood still for 140 ms (docs/design/
 * sun-dial-frames.md, "The first opening"). A picture is drawn by a program every page has
 * used already.
 *
 * It is painted the way the style sheet drew it: the gradient, with the middle taken out by a
 * radial mask that is clear up to 16.5 pixels from the rim and solid from 16. The
 * gradient mixed its colours in Oklab and a canvas mixes in sRGB, so the colours between two
 * of the ring's are mixed here and given to the canvas an eighth of a step apart.
 */
export function paintRing(canvas: HTMLCanvasElement, colours: readonly string[], side: number, scale: number): void {
  const px = Math.max(1, Math.round(side * scale));
  if (canvas.width !== px || canvas.height !== px) {
    canvas.width = px;
    canvas.height = px;
  }
  // `willReadFrequently` keeps the canvas with the processor: one that the graphics card
  // draws would need the same programs again.
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (context === null || colours.length < 2) return;
  const middle = px / 2;
  context.globalCompositeOperation = "source-over";
  context.clearRect(0, 0, px, px);
  // A conic gradient on a canvas starts at three o'clock; the ring starts at the top.
  const gradient = context.createConicGradient(-Math.PI / 2, middle, middle);
  const steps = (colours.length - 1) * RING_BETWEEN;
  for (let step = 0; step <= steps; step += 1) {
    const at = Math.min(colours.length - 2, Math.floor(step / RING_BETWEEN));
    const part = step / RING_BETWEEN - at;
    gradient.addColorStop(step / steps, mixColour(colours[at]!, colours[at + 1]!, part));
  }
  context.fillStyle = gradient;
  context.fillRect(0, 0, px, px);
  // One mask for both edges. The inner one as the style sheet had it. The rim the way the
  // browser smooths a round corner: by how far a point is from the edge, over one device
  // pixel, half of it to each side. A circle filled on the canvas is smoothed by how much of
  // each point it covers, which comes out a little differently along the rim.
  const reach = middle + 0.5;
  const mask = context.createRadialGradient(middle, middle, 0, middle, middle, reach);
  const clear = Math.max(0, (middle - (RING_BAND + RING_SOFT) * scale) / reach);
  const solid = Math.max(clear, (middle - RING_BAND * scale) / reach);
  mask.addColorStop(0, "rgb(0 0 0 / 0)");
  mask.addColorStop(clear, "rgb(0 0 0 / 0)");
  mask.addColorStop(solid, "#000");
  // Over that pixel the ring thins out as the square of the distance: the style sheet rounded
  // the gradient and its mask alike, and each took its share at the rim.
  for (let part = 0; part <= RIM_STEPS; part += 1) {
    const cover = 1 - part / RIM_STEPS;
    mask.addColorStop((middle - 0.5 + part / RIM_STEPS) / reach, `rgb(0 0 0 / ${(cover * cover).toFixed(4)})`);
  }
  context.globalCompositeOperation = "destination-in";
  context.fillStyle = mask;
  context.fillRect(0, 0, px, px);
  context.globalCompositeOperation = "source-over";
}

/** The parts of a day the dial names, by the twilight bands the sky is keyed to. */
export type Phase = "day" | "golden" | "dawn" | "dusk" | "twilight" | "night";

/** The part of the day a time falls in. */
export function phaseOf(day: Day, minutes: number): Phase {
  const elevation = day.elevationAt(minutes);
  if (elevation >= 6) return "day";
  if (elevation >= 0) return "golden";
  if (elevation >= -6) return day.elevationAt(minutes + 1) > elevation ? "dawn" : "dusk";
  if (elevation >= -18) return "twilight";
  return "night";
}

const smooth = (from: number, to: number, value: number): number => {
  const t = Math.min(1, Math.max(0, (value - from) / (to - from)));
  return t * t * (3 - 2 * t);
};

/**
 * How the sun itself is drawn at an elevation. By day it has its rays. They draw in as it nears
 * the horizon, and under it the disc fades to a crescent (chrome/Sundial.svelte). Both run from
 * 0 to 1 and change with every fraction of a degree, so nothing flips.
 */
export function sunShape(elevation: number): { rays: number; moon: number } {
  return { rays: smooth(-4, 6, elevation), moon: 1 - smooth(-12, -2, elevation) };
}

/**
 * A critically damped spring, moved on by `dt` seconds: where it is and how fast it goes
 * afterwards. It is the spring of lib/motion.ts (`springAt`) worked out for any start and any
 * speed, so a movement that is turned round keeps the speed it had and never jumps. With a
 * damping ratio of 1 it does not swing back.
 */
export function springStep(
  spring: Spring,
  at: number,
  speed: number,
  target: number,
  dt: number,
): [at: number, speed: number] {
  const omega = (2 * Math.PI) / spring.response;
  const away = at - target;
  const drift = speed + omega * away;
  const decay = Math.exp(-omega * dt);
  return [target + (away + drift * dt) * decay, (drift - omega * (away + drift * dt)) * decay];
}

/** How quickly a sun that was let go while moving loses its speed: the time, in seconds, in
 * which the speed falls to 37 percent. */
export const COAST_S = 0.28;

/**
 * How closely the sun keeps to the hand that turns it, in seconds: the time in which what lies
 * between them falls to about a third. The sun is not put under the pointer on the frame the
 * pointer moves. It goes toward it, so a hand that trembles or stops and starts does not make
 * the sun and the sky do the same. At a steady turn the sun is this far behind in time: 20
 * pixels at 250 pixels a second.
 */
export const FOLLOW_S = 0.08;

/**
 * How much longer the sun takes to follow a hand that is nearer the middle than the ring is.
 * There the same travel of the hand is a larger turn, so the sun takes its time over it in
 * the same measure, up to four times.
 */
export function slowAt(radius: number, ring: number): number {
  return Math.min(4, Math.max(1, ring / Math.max(radius, 1)));
}

/**
 * A sun that follows the hand: how far it goes in `dt` seconds toward a place `left` minutes of
 * the day away. The same way is gone in two short frames as in one long one. The last twentieth
 * of a minute is closed in one step.
 */
export function follow(left: number, dt: number, slow = 1): number {
  if (Math.abs(left) < 0.05) return left;
  return left * (1 - Math.exp(-dt / (FOLLOW_S * slow)));
}

/** A sun let go at `speed`, `dt` seconds on: how far it went and the speed it has left. */
export function coast(speed: number, dt: number): [travel: number, speed: number] {
  const left = Math.exp(-dt / COAST_S);
  return [speed * COAST_S * (1 - left), speed * left];
}
