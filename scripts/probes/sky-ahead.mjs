// <wtl> project: orca | file: scripts/probes/sky-ahead.mjs | author: watchthelight </wtl>
// Measures that the night sky's finer map (docs/design/milky-way.md) is on disk before the
// window can be used (the loading window waits for it on a first start, so the two can fall in
// the same millisecond), and so before the sky can be turned to night: Orca starts with an empty
// map folder (`ORCA_DEV_SKY_DIR`) and an empty WebView2 profile, and the shell's own log says
// when the window was shown (`revealed_ms`) and when the map was on disk. A second start with the
// same folder must find it kept. Then the page is put at night and the map is watched coming in:
// in hand, then faded in over the sky's own time (`--t-sky`).
//
// Wants the build with the pages inside: pnpm -C apps/desktop tauri build --debug --no-bundle.
// A simulated player, no accounts. The window is on screen about forty seconds over two starts.
//
// Usage: node scripts/probes/sky-ahead.mjs [port]
// Prints one JSON object.
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";

const port = Number(process.argv[2] ?? "43199");
const path = (relative) => new URL(relative, import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const stamp = Date.now();
const maps = path(`../../target/probes/sky-ahead-${stamp}/maps`);
const profile = path(`../../target/probes/sky-ahead-${stamp}/webview`);
mkdirSync(maps, { recursive: true });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function launch() {
  const child = spawn(path("../../target/debug/orca.exe"), [], {
    env: {
      ...process.env,
      CC: "",
      ORCA_DEV_MANY: "1",
      ORCA_DEV_ACCOUNTS: "off",
      ORCA_DEV_PLAYER: "sim",
      ORCA_DEV_DEBUG_PORT: String(port),
      ORCA_DEV_SKY_DIR: maps,
      WEBVIEW2_USER_DATA_FOLDER: profile,
      RUST_LOG: "info",
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  const seen = { revealedMs: null, map: null, maps: [] };
  const read = (chunk) => {
    for (const line of String(chunk).split(/\r?\n/)) {
      const revealed = /"revealed_ms":(\d+)/.exec(line);
      if (revealed) seen.revealedMs = Number(revealed[1]);
      const map = /sky map (\d+) on disk at (\d+) ms after launch \(([^)]+)\)/.exec(line);
      if (map) {
        // One line for each level up to the largest display's; the last is when all are in.
        seen.maps.push({ level: Number(map[1]), onDiskMs: Number(map[2]), how: map[3] });
        seen.map = seen.maps.reduce((a, b) => (b.onDiskMs > a.onDiskMs ? b : a));
      }
      const failed = /sky map (\d+): (.*)$/.exec(line);
      if (failed && !map) seen.map = { level: Number(failed[1]), failed: failed[2] };
    }
  };
  child.stdout.on("data", read);
  child.stderr.on("data", read);
  return { child, seen };
}

async function page() {
  for (let i = 0; i < 150; i += 1) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const found = list.find(
        (t) => t.type === "page" && t.url.startsWith("https://tauri.localhost/") && !t.url.includes("splash"),
      );
      if (found !== undefined) return found.webSocketDebuggerUrl;
    } catch {
      // Not up yet.
    }
    await wait(200);
  }
  throw new Error("the page never answered on the debugging port");
}

async function connect() {
  const socket = new WebSocket(await page());
  await new Promise((r) => socket.addEventListener("open", r));
  let id = 0;
  const waiting = new Map();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.id !== undefined) waiting.get(message.id)?.(message);
  });
  const run = (expression) =>
    new Promise((resolve, reject) => {
      id += 1;
      waiting.set(id, (m) =>
        m.error || m.result?.exceptionDetails
          ? reject(new Error(m.error?.message ?? m.result.exceptionDetails.text))
          : resolve(m.result.result.value),
      );
      socket.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
    });
  return { run, close: () => socket.close() };
}

const measures = `performance.getEntriesByType("measure").filter((e) => e.name.startsWith("orca:night-sky") && !e.name.endsWith("draw")).map((e) => e.name.slice(15) + " " + Math.round(e.duration) + " ms")`;

/** A longitude where the local solar time is about 1:00 now. */
function nightLongitude() {
  const now = new Date();
  let lon = (1 - (now.getUTCHours() + now.getUTCMinutes() / 60)) * 15;
  while (lon > 180) lon -= 360;
  while (lon < -180) lon += 360;
  return Math.round(lon * 100) / 100;
}

const result = { folder: maps };

// First start: nothing on disk.
{
  const { child, seen } = launch();
  const { run, close } = await connect();
  for (let i = 0; i < 300 && seen.revealedMs === null; i += 1) await wait(100);
  await wait(15000); // a level still coming after the cap logs late
  result.first = { ...seen, beforeShown: seen.map?.onDiskMs !== undefined && seen.revealedMs !== null ? seen.map.onDiskMs <= seen.revealedMs : null };
  result.first.pageAtDay = await run(measures);
  // Night, with the map already in hand: it must fade in, not pop.
  await run(`localStorage.setItem("sky.live","1");localStorage.setItem("sky.lat","40");localStorage.setItem("sky.lon","${nightLongitude()}");localStorage.removeItem("sky.held");location.reload();1`);
  await wait(9000);
  result.first.pageAtNight = await run(measures);
  result.first.window = await run("[innerWidth, innerHeight, devicePixelRatio]");
  close();
  child.kill();
  await wait(1500);
}

// Second start: the map is kept.
{
  const { child, seen } = launch();
  const { run, close } = await connect();
  for (let i = 0; i < 300 && (seen.revealedMs === null || seen.map === null); i += 1) await wait(100);
  await wait(6000);
  result.second = { ...seen, beforeShown: seen.map?.onDiskMs !== undefined && seen.revealedMs !== null ? seen.map.onDiskMs <= seen.revealedMs : null };
  result.second.page = await run(measures);
  close();
  child.kill();
}

console.log(JSON.stringify(result, null, 2));
process.exit(0);
