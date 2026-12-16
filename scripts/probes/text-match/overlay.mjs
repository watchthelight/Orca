// <wtl> project: orca | file: scripts/probes/text-match/overlay.mjs | author: watchthelight </wtl>
// Puts known lines of text on a flat ground into Orca's page, in the page's own faces, and
// saves where the browser put each line and the browser's picture of them, for
// scripts/probes/text-match (docs/decisions/0025).
//
//   node overlay.mjs <port> <runs.json> <picture.png> [scale]
//
// The port is the debugging port of a debug build (ORCA_DEV_DEBUG_PORT) that runs the
// simulated player. A scale, such as 1.5, has the browser draw the page as on a display of
// that scale. The lines stand on a layer the browser gives no colour-fringed text, as the
// program's own screens do (`will-change: transform`). Nothing of the page is changed for
// longer than the picture takes: the lines are removed again.
import { writeFileSync } from "node:fs";
const [port, outJson, outPng, scale] = process.argv.slice(2);
const target = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((e) => e.type === "page");
const ws = new WebSocket(target.webSocketDebuggerUrl); await new Promise((d) => ws.addEventListener("open", d));
let next = 0; const waiting = new Map();
ws.addEventListener("message", (ev) => { const m = JSON.parse(ev.data); if (waiting.has(m.id)) { waiting.get(m.id)(m.result); waiting.delete(m.id); } });
const send = (method, params = {}) => new Promise((res) => { const id = ++next; waiting.set(id, res); ws.send(JSON.stringify({ id, method, params })); });
if (scale) await send("Emulation.setDeviceMetricsOverride", { width: 1100, height: 740, deviceScaleFactor: Number(scale), mobile: false });
const lines = [
  ["DM Sans Variable", 12, 400, "Connected to Spotify"],
  ["DM Sans Variable", 14, 400, "Updates and the desktop shortcut"],
  ["DM Sans Variable", 14, 600, "Waiting for your friends"],
  ["DM Sans Variable", 16, 500, "Create a Pod"],
  ["DM Sans Variable", 16, 600, "Spotify AV To Wy"],
  ["DM Sans Variable", 18, 600, "Leave Pod"],
  ["Cormorant Garamond Variable", 34, 600, "Night Drive Tomorrow"],
  ["DM Mono", 14, 400, "K7Q2-M9XD 128 ms"],
];
const out = (await send("Runtime.evaluate", { returnByValue: true, awaitPromise: true, expression: `(async () => {
  document.getElementById("probe-overlay")?.remove();
  const root = document.createElement("div"); root.id = "probe-overlay";
  root.style.cssText = "position:fixed;left:0;top:0;width:760px;height:420px;z-index:2147483647;background:rgb(253,243,214);will-change:transform";
  const dark = document.createElement("div"); dark.style.cssText = "position:absolute;left:380px;top:0;width:380px;height:420px;background:rgb(24,42,68)"; root.append(dark);
  const lines = ${JSON.stringify(lines)}; const made = [];
  lines.forEach(([family, size, weight, text], i) => {
    for (const [ground, left, color, bg] of [["light", 12, "rgb(73,55,45)", [253,243,214]], ["dark", 392.37, "rgb(255,246,223)", [24,42,68]]]) {
      const el = document.createElement("div");
      el.style.cssText = "position:absolute;white-space:nowrap;left:" + left + "px;top:" + (10 + i * 50) + "px;font:" + weight + " " + size + "px/1.4 '" + family + "';color:" + color;
      const mark = document.createElement("i"); mark.style.cssText = "display:inline-block;width:0;height:0";
      const span = document.createElement("span"); span.textContent = text; el.append(mark, span); root.append(el);
      made.push({ family, size, weight, text, ground, color, bg, mark, span });
    }
  });
  document.body.append(root); await document.fonts.ready; await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  return { dpr: devicePixelRatio, runs: made.map((m) => { const b = m.span.getBoundingClientRect(); return { family: m.family, size: m.size, weight: m.weight, text: m.text, ground: m.ground, color: m.color.match(/\\d+/g).map(Number), bg: m.bg, x: b.x, top: b.y, w: b.width, h: b.height, baseline: m.mark.getBoundingClientRect().bottom }; }) };
})()` })).result.value;
await new Promise((r) => setTimeout(r, 400));
const shot = await send("Page.captureScreenshot", { format: "png", clip: { x: 0, y: 0, width: 760, height: 420, scale: 1 } });
writeFileSync(outPng, Buffer.from(shot.data, "base64")); writeFileSync(outJson, JSON.stringify(out, null, 1));
await send("Runtime.evaluate", { expression: `document.getElementById("probe-overlay")?.remove()` });
if (scale) await send("Emulation.clearDeviceMetricsOverride");
console.log("dpr", out.dpr); for (const r of out.runs.filter((r) => r.ground === "light")) console.log(r.text.padEnd(34), r.size, r.weight, "x", r.x, "w", r.w.toFixed(3), "top", r.top, "h", r.h.toFixed(2), "baseline", r.baseline);
process.exit(0);
