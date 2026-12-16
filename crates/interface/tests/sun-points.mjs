// <wtl> project: orca | file: crates/interface/tests/sun-points.mjs | author: watchthelight </wtl>
// Prints what the TypeScript sun (apps/desktop/src/lib/sun.ts) gives for a spread of moments
// and places: milliseconds since 1970, latitude, longitude, elevation, azimuth. The lines are
// kept in crates/interface/tests/sun-points.txt, and tests/sun.rs holds the Rust sun to them.
//
//   node crates/interface/tests/sun-points.mjs > crates/interface/tests/sun-points.txt
//
// Needs a Node that runs TypeScript files as they are (23.6 or later).
import { sunPosition } from "../../../apps/desktop/src/lib/sun.ts";

console.log("# <wtl> project: orca | file: crates/interface/tests/sun-points.txt | author: watchthelight </wtl>");
const moments = ["2024-02-29T23:59:59Z", "2026-01-01T00:00:00Z", "2026-03-20T12:00:00Z", "2026-06-21T03:30:15Z", "2026-09-22T18:45:00Z", "2026-12-16T14:12:26Z", "2027-12-31T23:00:00Z", "2100-07-04T09:09:09Z"];
const places = [[51.48, 0], [0, 0], [-33.87, 151.21], [64.15, -21.94], [35.68, 139.69], [-54.8, -68.3], [89.9, 10], [40.71, -74.01]];
for (const moment of moments) {
  for (const [latitude, longitude] of places) {
    const when = new Date(moment);
    const { elevation, azimuth } = sunPosition(when, latitude, longitude);
    console.log(`${when.getTime()} ${latitude} ${longitude} ${elevation.toFixed(9)} ${azimuth.toFixed(9)}`);
  }
}
