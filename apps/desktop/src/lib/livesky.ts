// <wtl> project: orca | file: apps/desktop/src/lib/livesky.ts | author: watchthelight </wtl>
// Runs the live sky (docs/design/live-sky.md): on a slow timer it reads the place the listener
// set, works out the sun's elevation now, and paints the sky. It only moves the window's own
// colour variables, so when Sunrise is not what shows (a Pod's artwork is), it changes nothing a
// person sees; the colours are there for the moment Sunrise returns.
//
// The document carries which foreground the sky needs (tokens.css): `night` while it is dark,
// so the foreground turns pale, `blue` under the blue of the day, `day` on a low and warm sun.
// With the sky off, or no place set, it clears what it set and the static Sunrise returns.
//
// The dial in the title bar (chrome/Sundial.svelte, docs/design/sun-dial.md) sets the sun to a
// time of day by hand. That goes through here too: a time that is held takes the place of the
// present, and everything else is the same sky.

import { angleOf, dayOf, minutesNow, type Day } from "./dial";
import { skyHeld, skyLive, skyPlace, storeSkyHeld } from "./profile";
import { applySky } from "./sky";

const VARS = [
  "--sun-light",
  "--sun-pale",
  "--sun-ivory",
  "--sun-apricot",
  "--sun-peach",
  "--sun-blush",
  "--sky-backing",
  "--art-ground",
  "--stars",
  "--sky-angle",
];

/** What the sky shows and why. */
export interface SkyState {
  /** What decides the sky: the real sun, a time set by hand, or neither (the static Sunrise). */
  source: "sun" | "hand" | "sunrise";
  /** The time of day the sky shows, in minutes after midnight. Null for the static Sunrise. */
  minutes: number | null;
  /** The sun's elevation the sky is painted for, in degrees. Null for the static Sunrise. */
  elevation: number | null;
  /** The day the dial turns through: today at the listener's place, or the even day. */
  day: Day;
  /** Whether the sky follows the real sun when no time is held. */
  follows: boolean;
}

/** A time the hand is moving the sun through right now. It is not kept until it is let go. */
let hand: number | null = null;
/** The time of day and the elevation the sky was last painted for. Null while the static
 * Sunrise shows. */
let drawn: string | null = null;
const watchers = new Set<(state: SkyState) => void>();

let kept: { key: string; day: Day } | null = null;

/** Today's path of the sun, worked out once for a place and a date. */
function today(): Day {
  const place = skyPlace();
  const now = new Date();
  const key =
    place === null ? "even" : `${place.lat} ${place.lon} ${now.getFullYear()} ${now.getMonth()} ${now.getDate()}`;
  if (kept === null || kept.key !== key) kept = { key, day: dayOf(place, now) };
  return kept.day;
}

/** What the sky is to show at this moment. */
export function skyNow(): SkyState {
  const day = today();
  const follows = skyLive() && day.real;
  const held = hand ?? skyHeld();
  if (held !== null) {
    return { source: "hand", minutes: held, elevation: day.elevationAt(held), day, follows };
  }
  if (follows) {
    const minutes = minutesNow(new Date());
    return { source: "sun", minutes, elevation: day.elevationAt(minutes), day, follows };
  }
  return { source: "sunrise", minutes: null, elevation: null, day, follows };
}

function clear(): void {
  const style = document.documentElement.style;
  for (const name of VARS) style.removeProperty(name);
  delete document.documentElement.dataset.sky;
  drawn = null;
}

/** Reads the settings and paints the sky for right now, or clears it. */
function paint(): void {
  const state = skyNow();
  if (state.elevation === null) {
    clear();
  } else if (`${state.minutes} ${state.elevation}` !== drawn) {
    const sky = applySky(state.elevation, angleOf(state.minutes ?? 0));
    document.documentElement.dataset.sky = sky.ink === "pale" ? "night" : sky.ink === "blue" ? "blue" : "day";
    drawn = `${state.minutes} ${state.elevation}`;
  }
  for (const watcher of watchers) watcher(state);
}

let timer: ReturnType<typeof setInterval> | null = null;

/** Paints the sky now and keeps it current. Call `refreshLiveSky` after the settings change, and
 * `stopLiveSky` to stop. */
export function startLiveSky(): void {
  paint();
  if (timer === null) {
    // Once a minute is plenty: the sun moves at most a quarter of a degree in that time.
    timer = setInterval(paint, 60_000);
    document.addEventListener("visibilitychange", onVisible);
  }
}

function onVisible(): void {
  if (document.visibilityState === "visible") paint();
}

/** Repaints at once, for after a change to the sky settings. */
export function refreshLiveSky(): void {
  paint();
}

/** Stops the timer and clears the sky back to the static Sunrise. */
export function stopLiveSky(): void {
  if (timer !== null) {
    clearInterval(timer);
    timer = null;
    document.removeEventListener("visibilitychange", onVisible);
  }
  clear();
}

/**
 * Calls `report` after every painting of the sky, with what it shows. Returns the function that
 * stops it.
 */
export function watchSky(report: (state: SkyState) => void): () => void {
  watchers.add(report);
  return () => {
    watchers.delete(report);
  };
}

/**
 * The hand moves the sun: paints the sky for a time of day at once. While this goes on the
 * document carries `data-sky-hand`, which takes the slow fade off the sky so that the colours
 * are under the hand on the frame it moves (styles/base.css). Nothing is kept yet.
 */
export function moveSky(minutes: number): void {
  hand = minutes;
  document.documentElement.dataset.skyHand = "";
  paint();
}

/** The hand let go: the sky stays at this time of day until `releaseSky`. */
export function holdSky(minutes: number): void {
  hand = null;
  delete document.documentElement.dataset.skyHand;
  storeSkyHeld(minutes);
  paint();
}

/** Gives the sky back to the sun, or to the static Sunrise where it does not follow the sun. */
export function releaseSky(): void {
  hand = null;
  delete document.documentElement.dataset.skyHand;
  storeSkyHeld(null);
  paint();
}
