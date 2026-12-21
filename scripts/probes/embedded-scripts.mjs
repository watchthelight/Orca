// <wtl> project: orca | file: scripts/probes/embedded-scripts.mjs | author: watchthelight </wtl>
// Reads a built Orca program and checks the player scripts that are embedded in it: that all
// the scripts are there, and that each is one expression Orca's call can be built around
// (`(<script>)(arguments)`, crates/players/src/attach/mod.rs). Every release from 1.5.5 to 1.8.0
// shipped scripts that were several statements, and nothing looked at the program that was
// built. The release workflow runs this on the program before it is signed.
//
//   node scripts/probes/embedded-scripts.mjs target/release/orca.exe
//
// It works on a program built with ORCA_OBFUSCATE=1, whose scripts end in the wrapper
// scripts/obfuscate.mjs writes. It prints counts and verdicts and never the text of a script:
// the scripts are the closed part of Orca. Evaluating a script makes its function and does not
// call it, so nothing of a player is touched. Exits with 1 when anything is off.
import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import path from "node:path";

const here = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(path.join(here, "..", "..", "apps", "desktop", "package.json"));
const acorn = require("acorn");

const attach = path.resolve(here, "../../crates/players/src/attach");
const EXPECTED = readdirSync(attach).filter((name) => name.endsWith(".js")).length;
if (!EXPECTED) throw new Error("no player scripts to check");
const OPEN = "(()=>{";
const CLOSE = ";return orcaAttachEntry;})()";

const [, , program] = process.argv;
if (!program) {
  console.error("usage: node scripts/probes/embedded-scripts.mjs <Orca.exe>");
  process.exit(2);
}
// One byte, one character: the scripts are plain ASCII, and the places in the text are the
// places in the file.
const text = readFileSync(program).toString("latin1");

function parses(code) {
  try {
    return acorn.parse(code, { ecmaVersion: "latest", sourceType: "script" });
  } catch {
    return null;
  }
}

const found = [];
let problems = 0;
for (let end = text.indexOf(CLOSE); end >= 0; end = text.indexOf(CLOSE, end + 1)) {
  const stop = end + CLOSE.length;
  // The script begins at the nearest opening before its end from which the text is one program.
  let script = null;
  for (let from = text.lastIndexOf(OPEN, end); from >= 0 && end - from < 200_000; from = text.lastIndexOf(OPEN, from - 1)) {
    const candidate = text.slice(from, stop);
    if (parses(candidate) !== null) {
      script = candidate;
      break;
    }
  }
  if (script === null) {
    console.error(`a script ends at byte ${stop} and no beginning for it was found`);
    problems += 1;
    continue;
  }
  if (found.includes(script)) continue;
  found.push(script);
}

for (const [index, script] of found.entries()) {
  const label = `script ${index + 1} (${script.length} bytes)`;
  const call = parses(`(${script})("op", {}, [])`);
  const oneExpression = call !== null && call.body.length === 1 && call.body[0].type === "ExpressionStatement";
  let made = null;
  try {
    made = new Function(`return (${script});`)();
  } catch {
    made = null;
  }
  const isFunction = typeof made === "function" && made.constructor.name === "AsyncFunction";
  if (oneExpression && isFunction) {
    console.log(`${label}: one expression, an async function of ${made.length} arguments`);
  } else {
    console.error(`${label}: ${oneExpression ? "" : "does not parse inside Orca's call. "}${isFunction ? "" : "does not evaluate to an async function."}`);
    problems += 1;
  }
}

if (found.length !== EXPECTED) {
  console.error(`${found.length} embedded scripts found, ${EXPECTED} expected. A program built without ORCA_OBFUSCATE=1 has none this probe can find.`);
  problems += 1;
}
if (problems > 0) process.exit(1);
console.log(`all ${EXPECTED} embedded scripts can be called`);
