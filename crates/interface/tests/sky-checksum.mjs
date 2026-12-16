// <wtl> project: orca | file: crates/interface/tests/sky-checksum.mjs | author: watchthelight </wtl>
// Prints what the TypeScript sky (apps/desktop/src/lib/sky.ts) gives for every elevation
// from 90 to -90 degrees in tenths and close to the turn, one line each, and a checksum of
// all lines (FNV-1a, 64 bit). crates/interface/tests/sky.rs builds the same lines from the
// Rust sky and holds their checksum to the one printed here.
//
//   node crates/interface/tests/sky-checksum.mjs            the checksum and the line count
//   node crates/interface/tests/sky-checksum.mjs lines      every line
//
// Needs a Node that runs TypeScript files as they are (23.6 or later).
import { firmOf, holdOf, mixSky, skyAt, skyVars, TURN } from "../../../apps/desktop/src/lib/sky.ts";

const lines = [];
const elevations = [TURN + 0.001, TURN - 0.001];
for (let tenth = 900; tenth >= -900; tenth -= 1) elevations.push(tenth / 10);
for (const elevation of elevations) {
  const sky = skyAt(elevation);
  lines.push(`${elevation.toFixed(3)} ${sky.stops.join(" ")} ${sky.backing} ${sky.ground} ${sky.ink} ${sky.stars.toFixed(6)} ${firmOf(sky)} ${holdOf(sky).toFixed(1)}`);
}
// The way across the turn, and the angle of the light for every bearing in steps of 7.5.
for (let step = 0; step <= 20; step += 1) {
  const between = mixSky(skyAt(TURN), skyAt(TURN - 0.001), step / 20);
  lines.push(`turn ${step} ${between.stops.join(" ")} ${between.backing} ${between.ground}`);
}
for (let bearing = -360; bearing <= 720; bearing += 7.5) {
  lines.push(`bearing ${bearing.toFixed(1)} ${skyVars(skyAt(10), bearing)["--sky-angle"]}`);
}
let hash = 0xcbf29ce484222325n;
for (const byte of Buffer.from(lines.join("\n"), "utf8")) {
  hash ^= BigInt(byte);
  hash = (hash * 0x100000001b3n) & 0xffffffffffffffffn;
}
if (process.argv[2] === "lines") console.log(lines.join("\n"));
else console.log(`${lines.length} lines, checksum 0x${hash.toString(16).padStart(16, "0")}`);
