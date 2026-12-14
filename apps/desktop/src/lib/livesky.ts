// <wtl> project: orca | file: apps/desktop/src/lib/livesky.ts | author: watchthelight </wtl>
// Runs the live sky (docs/design/live-sky.md): on a slow timer it reads the place the listener
// set, works out the sun's elevation now, and paints the sky. It only moves the window's own
// colour variables, so when Sunrise is not what shows (a Pod's artwork is), it changes nothing a
// person sees; the colours are there for the moment Sunrise returns.
//
// `night` is written on the document while the sky is dark, so the foreground turns pale and stays
// legible (tokens.css). With the sky off, or no place set, it clears what it set and the static
// Sunrise returns.

import { applySky } from "./sky";
import { skyLive, skyPlace } from "./profile";
import { sunPosition } from "./sun";

const VARS = [
  "--sun-light",
  "--sun-pale",
  "--sun-ivory",
  "--sun-apricot",
  "--sun-peach",
  "--sun-blush",
  "--sky-backing",
];

function clear(): void {
  const style = document.documentElement.style;
  for (const name of VARS) style.removeProperty(name);
  delete document.documentElement.dataset.sky;
}

/** Reads the settings and paints the sky for right now, or clears it. */
function paint(): void {
  if (!skyLive()) {
    clear();
    return;
  }
  const place = skyPlace();
  if (place === null) {
    clear();
    return;
  }
  const { elevation } = sunPosition(new Date(), place.lat, place.lon);
  const sky = applySky(elevation);
  document.documentElement.dataset.sky = sky.pale ? "night" : "day";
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
