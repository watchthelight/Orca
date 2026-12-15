// <wtl> project: orca | file: scripts/probes/cover-list.mjs | author: watchthelight </wtl>
// Loads a list of cover addresses through the page's own cover loader (lib/art.ts) the way a
// library list does, and counts the images that end up as the browser's broken picture.
//
//   node scripts/probes/cover-list.mjs <debugging port of a development Orca> <file>
//
// The file has one https address of a cover per line, in the order of the list. The first 50
// are asked for and awaited, then the rest (a second page), and then every one again in one
// go into new images, as when the list is drawn again. It prints how many images there are,
// which ones are broken, and how many had no picture. It wants the development build, whose
// pages come from the page server, and fetches the covers from their hosts through the shell.
// Nothing is played. It leaves a box of small pictures in the window until the page reloads.
import { readFileSync } from "node:fs";
const [, , port, file] = process.argv;
const addresses = readFileSync(file, "utf8").split(/\r?\n/).filter(Boolean);
const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const t = list.find((e) => e.type === "page" && /localhost:1420|tauri\.localhost/.test(e.url));
const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise((d) => ws.addEventListener("open", d));
const js = `(async () => {
  const addresses = ${JSON.stringify(addresses)};
  const { shellArt } = await import("/src/lib/art.ts");
  const art = shellArt("spotify");
  const box = document.createElement("div"); box.id = "repro"; box.style.cssText = "position:fixed;left:0;top:40px;width:420px;height:300px;overflow:auto;z-index:99;background:#fff"; document.body.append(box);
  const imgs = [];
  const show = async (address) => { const img = document.createElement("img"); img.width = 40; img.height = 40; box.append(img); imgs.push(img); const url = await art.thumb({}, address); if (url !== null) img.src = url; else img.dataset.none = "1"; };
  await Promise.all(addresses.slice(0, 50).map(show));
  await new Promise((d) => setTimeout(d, 1500));
  const afterFirst = imgs.filter((i) => i.complete && i.naturalWidth === 0 && !i.dataset.none).length;
  await Promise.all(addresses.slice(50).map(show));
  await new Promise((d) => setTimeout(d, 2500));
  // The list is drawn again (back from a playlist, or Add tracks opened again): every row asks in one go.
  const first = imgs.splice(0, imgs.length); box.replaceChildren();
  await Promise.all(addresses.map(show));
  await new Promise((d) => setTimeout(d, 3000));
  const state = (i) => i.dataset.none ? "none" : (i.complete && i.naturalWidth > 0 ? "ok" : "broken");
  const states = imgs.map(state);
  return JSON.stringify({ n: imgs.length, noneAfterFirst: imgs.slice(0, 50).filter((i) => i.dataset.none).length, brokenAfterFirstPage: afterFirst, broken: states.map((s, at) => s === "broken" ? at : -1).filter((at) => at >= 0), none: states.filter((s) => s === "none").length, firstFour: states.slice(0, 4) });
})()`;
ws.addEventListener("message", (ev) => { const m = JSON.parse(ev.data); if (m.id === 1) { console.log(m.result.result?.value ?? JSON.stringify(m.result).slice(0, 500)); process.exit(0); } });
ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: js, awaitPromise: true, returnByValue: true } }));
