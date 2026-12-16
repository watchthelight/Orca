// <wtl> project: orca | file: crates/interface/tests/dial-points.mjs | author: watchthelight </wtl>
// Prints what the TypeScript dial (apps/desktop/src/lib/dial.ts) gives, for
// crates/interface/tests/dial.rs to hold the Rust dial to. Run it with the clock on UTC, so
// that a day is the same day wherever it is run:
//
//   TZ=UTC node crates/interface/tests/dial-points.mjs > crates/interface/tests/dial-points.txt
//
// Needs a Node that runs TypeScript files as they are (23.6 or later). dial.ts takes a type
// from lib/motion.ts, which a plain Node cannot load beside it: the import is of a type only
// and is erased.
import { register } from "node:module";

// The interface's modules name each other without an ending, which its bundler fills in.
register(
  "data:text/javascript," +
    encodeURIComponent(
      "export async function resolve(specifier, context, next) { try { return await next(specifier, context); } catch (error) { if (specifier.startsWith('.') && !/\\.[a-z]+$/.test(specifier)) return next(specifier + '.ts', context); throw error; } }",
    ),
);
const { angleOf, coast, dayOf, EVEN_DAY, follow, minutesOf, phaseOf, ringColours, shortest, slowAt, springStep, sunShape, wrapMinutes } = await import("../../../apps/desktop/src/lib/dial.ts");

const out = ["# <wtl> project: orca | file: crates/interface/tests/dial-points.txt | author: watchthelight </wtl>"];
const n = (value) => (value === null ? "none" : value.toFixed(9));
for (const minutes of [-1500.5, -720, -0.25, 0, 359.75, 720, 1080.5, 1439.999, 1440, 4000]) {
  out.push(`clock ${minutes} ${n(wrapMinutes(minutes))} ${n(angleOf(minutes))} ${n(minutesOf(minutes / 4))} ${n(shortest(minutes, 300))}`);
}
const days = [["even", EVEN_DAY]];
for (const [date, lat, lon] of [["2026-06-21", 51.48, 0], ["2026-12-16", 32.78, -96.8], ["2026-03-20", 0, 0], ["2026-06-21", 78.22, 15.65], ["2026-12-21", 78.22, 15.65], ["2026-09-22", -33.87, 151.21]]) {
  days.push([`${date} ${lat} ${lon}`, dayOf({ lat, lon }, new Date(`${date}T10:00:00Z`))]);
}
for (const [name, day] of days) {
  out.push(`day ${name} ${n(day.rise)} ${n(day.set)} ${n(day.still)}`);
  out.push(`ring ${ringColours(day).join(" ")}`);
  for (const minutes of [0, 123.4567, 360, 361.5, 719.99, 1080, 1300.25, 1439.9]) {
    out.push(`at ${minutes} ${n(day.elevationAt(minutes))} ${phaseOf(day, minutes)}`);
  }
}
for (const elevation of [-20, -12, -7.5, -4, -2, 0, 1.25, 6, 30]) {
  const { rays, moon } = sunShape(elevation);
  out.push(`shape ${elevation} ${n(rays)} ${n(moon)}`);
}
for (const [response, at, speed, target, dt] of [[0.35, 0, 0, 100, 0.016], [0.35, 40, 250, 100, 0.007], [0.5, 100, -80, 0, 0.1], [0.2, 5, 0, 5, 0.016]]) {
  const [place, rate] = springStep({ response }, at, speed, target, dt);
  out.push(`spring ${response} ${at} ${speed} ${target} ${dt} ${n(place)} ${n(rate)}`);
}
for (const [left, dt, slow] of [[0.04, 0.016, 1], [30, 0.016, 1], [-200, 0.007, 2.5], [12, 0.1, 4]]) {
  out.push(`follow ${left} ${dt} ${slow} ${n(follow(left, dt, slow))}`);
}
for (const [radius, ring] of [[0, 60], [10, 60], [30, 60], [60, 60], [90, 60]]) out.push(`slow ${radius} ${ring} ${n(slowAt(radius, ring))}`);
for (const [speed, dt] of [[300, 0.016], [-120, 0.1], [0, 1]]) {
  const [travel, left] = coast(speed, dt);
  out.push(`coast ${speed} ${dt} ${n(travel)} ${n(left)}`);
}
console.log(out.join("\n"));
