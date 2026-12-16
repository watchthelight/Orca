// <wtl> project: orca | file: scripts/probes/catalog-codes.mjs | author: watchthelight </wtl>
// Times one search of a player page's catalog script for a text, run inside the page behind a
// debugging port: how long it took, how many rows came back, and how many rows each recording
// code (ISRC) got. For asking about several codes in one request
// (docs/decisions/0022-who-has-a-track-before-it-is-queued.md). It searches only: nothing is
// loaded or played, and nothing about the listener is read.
//
//   node scripts/probes/catalog-codes.mjs <port> <catalog script file> <text> [page address prefix]
//
// The script file is one of the attach scripts (the real ones are in the private repository).
// A text of codes with commas between them is one request where the script takes several.
import { readFileSync } from "node:fs";
const [, , port, file, text, prefix = "https://music.apple.com/"] = process.argv;
const body = readFileSync(file, "utf8");
const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const t = list.find((e) => e.type === "page" && e.url.startsWith(prefix));
const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise((d) => ws.addEventListener("open", d));
const expression = `(async () => { const t0 = performance.now(); const r = await (${body})("search", ${JSON.stringify(text)}, 20); const per = {}; for (const one of r.tracks || []) per[one.isrc] = (per[one.isrc] || 0) + 1; return JSON.stringify({ ms: Math.round(performance.now() - t0), ok: r.ok, why: r.why, rows: (r.tracks || []).length, per }); })()`;
ws.addEventListener("message", (ev) => { const m = JSON.parse(ev.data); if (m.id === 1) { console.log(m.result.result?.value ?? JSON.stringify(m.result).slice(0, 300)); process.exit(0); } });
ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
