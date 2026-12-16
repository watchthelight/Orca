// <wtl> project: orca | file: crates/interface/tests/motion-points.mjs | author: watchthelight </wtl>
// Prints what the TypeScript motion gives (apps/desktop/src/lib/motion.ts and the curve of
// lib/enter.ts), for crates/interface/tests/motion.rs to hold the Rust motion to.
//
//   node crates/interface/tests/motion-points.mjs > crates/interface/tests/motion-points.txt
//
// Needs a Node that runs TypeScript files as they are (23.6 or later).
import { register } from "node:module";

// The interface's modules name each other without an ending, which its bundler fills in.
register(
  "data:text/javascript," +
    encodeURIComponent(
      "export async function resolve(specifier, context, next) { try { return await next(specifier, context); } catch (error) { if (specifier.startsWith('.') && !/\\.[a-z]+$/.test(specifier)) return next(specifier + '.ts', context); throw error; } }",
    ),
);
const { EASE, SPRING_SMOOTH, SPRING_SNAPPY, springAt, springDuration } = await import("../../../apps/desktop/src/lib/motion.ts");
const { bezier } = await import("../../../apps/desktop/src/lib/enter.ts");

console.log("# <wtl> project: orca | file: crates/interface/tests/motion-points.txt | author: watchthelight </wtl>");
for (const [name, css] of Object.entries(EASE)) {
  const numbers = css.match(/[\d.]+/g).map(Number);
  const curve = bezier(...numbers);
  const values = [];
  for (let step = -1; step <= 41; step += 1) values.push(curve(step / 40).toFixed(9));
  console.log(`curve ${name} ${numbers.join(" ")} ${values.join(" ")}`);
}
for (const [name, spring] of [["smooth", SPRING_SMOOTH], ["snappy", SPRING_SNAPPY]]) {
  const values = [];
  for (let step = 0; step <= 40; step += 1) values.push(springAt(spring, step / 50).toFixed(9));
  console.log(`spring ${name} ${spring.response} ${springDuration(spring)} ${values.join(" ")}`);
}
