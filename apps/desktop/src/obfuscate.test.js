// <wtl> project: orca | file: apps/desktop/src/obfuscate.test.js | author: watchthelight </wtl>
// The release build tangles the player scripts with scripts/obfuscate.mjs before it embeds them.
// Orca calls a script as `(<script>)(arguments)`, so what comes out has to be one function
// expression. From 1.5.5 to 1.8.0 it was several statements, and every call into Spotify and
// TIDAL ended in "SyntaxError: Unexpected token" in a released program while every development
// build worked. This runs the real step and calls its output the way Orca does.
//
// Plain JavaScript on purpose: it uses Node's own modules, and the type check of the interface
// has no types for those.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const step = join(root, "scripts", "obfuscate.mjs");
const scripts = join(root, "crates", "players", "src", "attach");
const work = mkdtempSync(join(tmpdir(), "orca-obfuscate-"));

/** The same cut as `script_body` in crates/players/src/attach/mod.rs. */
function body(script) {
  let start = 0;
  for (const line of script.split("\n")) {
    if (line.startsWith("//") || line.trim() === "") start += line.length + 1;
    else break;
  }
  return script.slice(start).trimEnd();
}

function obfuscated(name, source) {
  const from = join(work, `in-${name}`);
  const to = join(work, `out-${name}`);
  writeFileSync(from, source);
  execFileSync("node", [step, from, to], { cwd: root, stdio: "pipe" });
  return readFileSync(to, "utf8");
}

/** Calls a script as Orca does: the body in parentheses, then the arguments. */
function call(script, args) {
  return new Function(`return (${body(script)})(${args});`)();
}

const sample = `// A script like the real ones: comment lines, then one async function.
//
async (op, args, known) => {
  const table = { greet: "hello", bye: "so long" };
  const count = (list) => list.filter((item) => item !== null).length;
  if (op === "greet") return { ok: true, said: table.greet + ", " + String(args.name), known: count(known) };
  if (op === "bye") return { ok: true, said: table.bye };
  return { ok: false, why: "unknown operation " + op };
}`;

describe("the obfuscated player scripts", () => {
  it("are one expression that Orca's call can be built around", async () => {
    const out = obfuscated("sample.js", sample);
    expect(out).not.toBe(sample);
    for (const args of ['"greet", { name: "Sam" }, [1, null, 3]', '"bye", {}, []', '"else", {}, []']) {
      expect(await call(out, args), args).toEqual(await call(sample, args));
    }
  });

  it("hold for every script that is embedded, as the placeholders stand in for them here", async () => {
    const names = readdirSync(scripts).filter((name) => name.endsWith(".js"));
    expect(names).toHaveLength(20);
    for (const name of names) {
      const source = readFileSync(join(scripts, name), "utf8");
      const out = obfuscated(name, source);
      expect(await call(out, '"any", {}, []'), name).toEqual(await call(source, '"any", {}, []'));
    }
    // Fourteen scripts took about ten seconds on a quiet machine; there are seventeen now, and
    // the checks before a commit run beside the Rust ones.
  }, 45_000);

  it("refuse a source that is not one async function, instead of shipping it", () => {
    expect(() => obfuscated("two.js", "const a = 1;\nasync () => a")).toThrow();
    expect(() => obfuscated("sync.js", "(op) => op")).toThrow();
  });
});
