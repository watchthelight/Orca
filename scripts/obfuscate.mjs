// <wtl> project: orca | file: scripts/obfuscate.mjs | author: watchthelight </wtl>
// Obfuscate one attach script for the shipped build. Called by crates/players/build.rs when
// ORCA_OBFUSCATE=1. Usage: node scripts/obfuscate.mjs <in.js> <out.js>
//
// Safety comes from the configuration, not from guesswork: global names and object property
// names are NEVER renamed, so every call into the Spotify or TIDAL page keeps the exact name it
// had. Only local variables are renamed, and string literals are moved into an array that decodes
// to identical values at run time.
//
// The shape matters as much as the names. Orca calls a script as `(<script>)(arguments)`
// (crates/players/src/attach/mod.rs), so a script is one function expression and nothing else.
// The obfuscator turns a file into several statements: the function, a table of strings and the
// code that reads it. Left like that, the call is a syntax error in the player's page, and every
// release from 1.5.5 to 1.8.0 shipped that way. So the function is given a name first, and the
// statements are wrapped into one expression that hands the function back.
//
// After obfuscating, this script checks three things and exits non-zero when one fails, so the
// build fails instead of shipping a broken script: every external name used by the source still
// appears in the output, the output is one expression that parses inside the very call Orca
// builds, and evaluating it gives an async function taking as many arguments as the source's.
//
// Limits (see docs/LICENSING.md and the 1.5.5 notes): the scripts still ship inside Orca.exe and
// can be extracted and de-obfuscated by a determined person. This raises the effort to read them;
// it does not keep them secret.

import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import path from "node:path";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "..");
// Resolve the tooling from the desktop app's node_modules, which CI and local dev install.
const require = createRequire(path.join(repoRoot, "apps", "desktop", "package.json"));
const JavaScriptObfuscator = require("javascript-obfuscator");
const acorn = require("acorn");

const [, , inPath, outPath] = process.argv;
if (!inPath || !outPath) {
  console.error("usage: node scripts/obfuscate.mjs <in.js> <out.js>");
  process.exit(2);
}

const source = readFileSync(inPath, "utf8");
const name = path.basename(inPath);

function parse(code, label) {
  try {
    return acorn.parse(code, { ecmaVersion: "latest", sourceType: "script" });
  } catch (e) {
    console.error(`obfuscate: ${name}: ${label} is not valid JavaScript: ${e.message}`);
    process.exit(1);
  }
}

// The external surface to preserve: the property name in every plain member access, like the
// `getContents` in `PlaylistAPI.getContents()`. The configuration never renames these (local
// variable names are renamed, which is fine, and string literals are encoded but decode to the
// same value, which is also fine), so each of these must still appear as a token in the output.
// If a config change ever started renaming properties, these would vanish and the check fires.
// Computed accesses (`node[key]`) carry a string, which the string array handles, so they are not
// collected here.
function externalNames(ast) {
  const names = new Set();
  const visit = (node) => {
    if (!node || typeof node.type !== "string") return;
    if (node.type === "MemberExpression" && !node.computed && node.property?.type === "Identifier") {
      names.add(node.property.name);
    }
    for (const key of Object.keys(node)) {
      const child = node[key];
      if (Array.isArray(child)) child.forEach(visit);
      else if (child && typeof child.type === "string") visit(child);
    }
  };
  visit(ast);
  return names;
}

const srcAst = parse(source, "source");
const wanted = externalNames(srcAst);

// The source is one function expression, after its comment lines.
const [only, ...rest] = srcAst.body;
const entry = only?.type === "ExpressionStatement" ? only.expression : null;
if (rest.length > 0 || entry === null || !/FunctionExpression$/.test(entry.type) || !entry.async) {
  console.error(`obfuscate: ${name}: the source has to be one async function expression`);
  process.exit(1);
}
// A name at the top level is never renamed (renameGlobals is off), so the wrapper can hand it back.
const ENTRY = "orcaAttachEntry";
if (source.includes(ENTRY)) {
  console.error(`obfuscate: ${name}: the source uses the name ${ENTRY}, which this script needs`);
  process.exit(1);
}
const named = `var ${ENTRY} = ${source.slice(entry.start, entry.end)};`;

const result = JavaScriptObfuscator.obfuscate(named, {
  // Preserve every external reference: do not rename globals, and do not touch property names.
  renameGlobals: false,
  transformObjectKeys: false,
  // Rename only local identifiers.
  identifierNamesGenerator: "mangled-shuffled",
  // Move string literals into an array, but keep their values whole and unencoded. Encoding or
  // splitting them would also rewrite `a.b` member access into an encoded lookup, which keeps the
  // same behavior but makes the result impossible to verify statically against the source. Leaving
  // the values whole means every external API name stays a readable token, so the check below can
  // prove no external reference was renamed. The cost: string constants and API names stay
  // readable in the output. That is stated in the limits above.
  stringArray: true,
  stringArrayThreshold: 1,
  stringArrayEncoding: [],
  splitStrings: false,
  // Light structure tangling. The riskier, behavior-touching transforms are left off on purpose:
  // no dead-code injection, no self-defending, no debug protection, no console changes.
  controlFlowFlattening: true,
  controlFlowFlatteningThreshold: 0.6,
  deadCodeInjection: false,
  selfDefending: false,
  debugProtection: false,
  disableConsoleOutput: false,
  numbersToExpressions: true,
  simplify: true,
  compact: true,
  target: "browser",
});

const statements = result.getObfuscatedCode();
parse(statements, "obfuscated output");
// One expression: a function that runs the statements and returns the script's function.
const code = `(()=>{${statements};return ${ENTRY};})()`;

// The call as Orca builds it has to parse, with one statement in it.
const call = parse(`(${code})("op", {}, [])`, "the call Orca builds from the output");
if (call.body.length !== 1 || call.body[0].type !== "ExpressionStatement") {
  console.error(`obfuscate: ${name}: the output is not one expression`);
  process.exit(1);
}
// Evaluating the output runs the string table's own setup and nothing of the player: the
// script's function is made, not called. It has to be an async function of the same arity.
let made;
try {
  made = new Function(`return (${code});`)();
} catch (e) {
  console.error(`obfuscate: ${name}: the output throws when it is evaluated: ${e.message}`);
  process.exit(1);
}
const wantedArity = new Function(`return (${source.slice(entry.start, entry.end)});`)().length;
if (typeof made !== "function" || made.constructor.name !== "AsyncFunction" || made.length !== wantedArity) {
  console.error(`obfuscate: ${name}: the output does not evaluate to the script's async function`);
  process.exit(1);
}

const missing = [];
for (const want of wanted) {
  // A short alphanumeric name can appear by chance inside a mangled token, so only flag names of
  // three or more characters, which is every real API name here.
  if (want.length >= 3 && !code.includes(want)) missing.push(want);
}
if (missing.length > 0) {
  console.error(
    `obfuscate: ${name}: these names from the source are gone from the output, so an external ` +
      `reference may have been renamed. Aborting: ${missing.sort().join(", ")}`,
  );
  process.exit(1);
}

if (statements.length === 0 || code === source) {
  console.error(`obfuscate: ${name}: output is empty or unchanged`);
  process.exit(1);
}

writeFileSync(outPath, code);
console.error(`obfuscate: ${name}: ${source.length} -> ${code.length} bytes, ${wanted.size} names kept`);
