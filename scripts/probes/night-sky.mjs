// <wtl> project: orca | file: scripts/probes/night-sky.mjs | author: watchthelight </wtl>
// Measures the night sky (docs/design/milky-way.md) in the real program on this computer: how
// long the maps take to come in, how long each draw holds the page, how often it draws, what it
// costs the GPU process in memory and in work, that it stops drawing while the window is
// minimized and under reduced motion, and that it is gone under forced colours.
//
// Wants the build with the pages inside: pnpm -C apps/desktop tauri build --debug --no-bundle.
// Runs it with a simulated player (no player is started or touched), no accounts, its own
// WebView2 folder and its own sky settings, so the listener's Orca and settings are not touched.
// The window is on screen for about three minutes and is minimized once.
//
// Usage: node scripts/probes/night-sky.mjs [port] [WIDTHxHEIGHT]
// Prints one JSON object. Writes a capture of the night window to target/probes/night-sky.png.
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";

const [portText = "43195", size = "1100x740"] = process.argv.slice(2);
const port = Number(portText);
const path = (relative) => new URL(relative, import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const exe = path("../../target/debug/orca.exe");
const folder = path(`../../target/probes/night-sky-wv-${port}`);
mkdirSync(path("../../target/probes"), { recursive: true });

const child = spawn(exe, [], {
  env: {
    ...process.env,
    CC: "",
    ORCA_DEV_MANY: "1",
    ORCA_DEV_ACCOUNTS: "off",
    ORCA_DEV_PLAYER: "sim",
    ORCA_DEV_DEBUG_PORT: String(port),
    ORCA_DEV_SIZE: size,
    WEBVIEW2_USER_DATA_FOLDER: folder,
  },
  stdio: "ignore",
});

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

async function pageUrl() {
  for (let i = 0; i < 150; i += 1) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const found = list.find((t) => t.type === "page" && t.url.startsWith("https://tauri.localhost/") && !t.url.includes("splash"));
      if (found !== undefined) return found.webSocketDebuggerUrl;
    } catch {
      // Not up yet.
    }
    await wait(200);
  }
  throw new Error("the page never answered on the debugging port");
}

function connect(url) {
  const socket = new WebSocket(url);
  let id = 0;
  const waiting = new Map();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.id !== undefined) waiting.get(message.id)?.(message);
  });
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      id += 1;
      waiting.set(id, (m) => (m.error ? reject(new Error(m.error.message)) : resolve(m.result)));
      socket.send(JSON.stringify({ id, method, params }));
    });
  return new Promise((resolve) => socket.addEventListener("open", () => resolve({ send, close: () => socket.close() })));
}

const ps = (script) =>
  execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8" }).trim();

/** The WebView2 processes of this copy, found by its own folder in their command lines. */
function processes() {
  const out = ps(
    `Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like '*night-sky-wv-${port}*' } | ForEach-Object { "$($_.ProcessId) $(if ($_.CommandLine -match '--type=([a-z-]+)') { $Matches[1] } else { 'browser' })" }`,
  );
  return out
    .split(/\r?\n/)
    .filter(Boolean)
    .map((line) => {
      const [pid, type] = line.split(" ");
      return { pid: Number(pid), type };
    });
}

/** GPU memory the GPU process holds (dedicated and shared), and the private memory of each
 * process, in MB. */
function memory() {
  const list = processes();
  const gpu = list.find((p) => p.type === "gpu-process");
  const counters = gpu
    ? ps(
        `$s = (Get-Counter -Counter '\\GPU Process Memory(pid_${gpu.pid}_*)\\Dedicated Usage','\\GPU Process Memory(pid_${gpu.pid}_*)\\Shared Usage' -ErrorAction SilentlyContinue).CounterSamples; "$((($s | Where-Object Path -like '*dedicated*' | Measure-Object CookedValue -Sum).Sum)) $((($s | Where-Object Path -like '*shared*' | Measure-Object CookedValue -Sum).Sum))"`,
      ).split(" ")
    : ["0", "0"];
  const privateMb = {};
  for (const p of list) {
    const bytes = Number(ps(`(Get-Process -Id ${p.pid}).PrivateMemorySize64`));
    privateMb[p.type] = Math.round(((privateMb[p.type] ?? 0) + bytes / 1e6) * 10) / 10;
  }
  return {
    gpuDedicatedMb: Math.round((Number(counters[0]) / 1e6) * 10) / 10,
    gpuSharedMb: Math.round((Number(counters[1]) / 1e6) * 10) / 10,
    privateMb,
  };
}

/** The 3D engine's use by the GPU process over some seconds, in percent of one engine. */
function gpuWork(seconds) {
  const gpu = processes().find((p) => p.type === "gpu-process");
  if (!gpu) return null;
  const out = ps(
    `$all = (Get-Counter -Counter '\\GPU Engine(pid_${gpu.pid}_*engtype_3D)\\Utilization Percentage' -SampleInterval 1 -MaxSamples ${seconds} -ErrorAction SilentlyContinue).CounterSamples; [math]::Round((($all | Measure-Object CookedValue -Sum).Sum / ${seconds}), 3)`,
  );
  return Number(out);
}

/** A longitude where the local solar time is about `hour` now, so the real sky is at that hour. */
function longitudeAt(hour) {
  const now = new Date();
  const utc = now.getUTCHours() + now.getUTCMinutes() / 60;
  let lon = (hour - utc) * 15;
  while (lon > 180) lon -= 360;
  while (lon < -180) lon += 360;
  return Math.round(lon * 100) / 100;
}

const result = { size, port };
const ws = await connect(await pageUrl());
const run = async (expression) => {
  const answer = await ws.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (answer.exceptionDetails) throw new Error(answer.exceptionDetails.text);
  return answer.result.value;
};
await ws.send("Runtime.enable");
await wait(3000);

// A watcher of the sky's draws, put in again after each load.
const WATCH = `(() => {
  window.__sky = { draws: [], loads: [] };
  new PerformanceObserver((list) => {
    for (const e of list.getEntries()) {
      if (e.name === "orca:night-sky draw") window.__sky.draws.push({ at: e.startTime, ms: e.duration });
      if (e.name === "orca:night-sky load") window.__sky.loads.push(e.duration);
    }
  }).observe({ type: "measure", buffered: true });
  return true;
})()`;

async function settle(place, ms) {
  await run(`(() => {
    localStorage.setItem("sky.live", "1");
    localStorage.setItem("sky.lat", "${place.lat}");
    localStorage.setItem("sky.lon", "${place.lon}");
    localStorage.removeItem("sky.held");
    location.reload();
    return true;
  })()`).catch(() => {});
  await wait(2500);
  await run(WATCH);
  await wait(ms);
}

// Day: the sky is asleep; what the program costs without it.
const day = { lat: 40, lon: longitudeAt(12) };
await settle(day, 6000);
result.day = { place: day, draws: (await run("window.__sky.draws.length")), ...memory(), gpu3dPercent: gpuWork(15) };

// Night, the real sky turning: maps in, draws, memory, work.
const night = { lat: 40, lon: longitudeAt(1) };
await settle(night, 4000);
const loads = await run("window.__sky.loads");
const sampler = run(`new Promise((done) => {
  const gaps = [];
  let last = performance.now();
  const end = last + 20000;
  const step = (t) => { gaps.push(t - last); last = t; if (t < end) requestAnimationFrame(step); else done(gaps); };
  requestAnimationFrame(step);
})`);
const work = gpuWork(20);
const gaps = (await sampler).slice(5);
gaps.sort((a, b) => a - b);
const median = gaps[Math.floor(gaps.length / 2)];
await wait(40000);
const draws = await run("window.__sky.draws");
const span = draws.length > 1 ? (draws[draws.length - 1].at - draws[0].at) / 1000 : 0;
const shot = await ws.send("Page.captureScreenshot", { format: "png" });
writeFileSync(path("../../target/probes/night-sky.png"), Buffer.from(shot.data, "base64"));
result.night = {
  place: night,
  loadMs: loads.map((ms) => Math.round(ms)),
  draws: draws.length,
  secondsBetweenDraws: draws.length > 1 ? Math.round((span / (draws.length - 1)) * 10) / 10 : null,
  drawMs: {
    median: draws.length ? Math.round(draws.map((d) => d.ms).sort((a, b) => a - b)[Math.floor(draws.length / 2)] * 100) / 100 : null,
    max: draws.length ? Math.round(Math.max(...draws.map((d) => d.ms)) * 100) / 100 : null,
  },
  frames: {
    count: gaps.length,
    medianMs: Math.round(median * 100) / 100,
    over1_5x: gaps.filter((g) => g > median * 1.5).length,
    worstMs: Math.round(gaps[gaps.length - 1] * 100) / 100,
  },
  ...memory(),
  gpu3dPercent: work,
  // The finer map (skymap.rs): whether the page had it, and whether it went to the GPU. Give the
  // run a folder that already holds it with ORCA_DEV_SKY_DIR, or the shell fetches it.
  finer: await run(`performance.getEntriesByType("measure").filter((e) => /map \\d+ in hand|fine faded/.test(e.name)).map((e) => e.name.slice(15))`),
};

// Minimized: no draws at all, and one at once on the way back.
const main = ps(
  `(Get-Process -Id ${child.pid}).MainWindowHandle`,
);
const showWindow = (code) =>
  ps(
    `Add-Type -Name W -Namespace N -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr h, int c);'; [N.W]::ShowWindow([System.IntPtr]${main}, ${code})`,
  );
const before = await run("window.__sky.draws.length");
showWindow(6);
await wait(1000);
const hidden = await run("document.hidden");
await wait(20000);
const whileMinimized = (await run("window.__sky.draws.length")) - before;
const restoredAt = await run("performance.now()");
showWindow(9);
await wait(1500);
const afterRestore = await run(`window.__sky.draws.filter((d) => d.at > ${restoredAt}).map((d) => Math.round(d.at - ${restoredAt}))`);
result.minimized = { documentHidden: hidden, drawsIn20s: whileMinimized, firstDrawAfterRestoreMs: afterRestore[0] ?? null };

// Less motion: after the draw that is due, none for a minute.
await ws.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
await wait(12000);
const reducedStart = await run("window.__sky.draws.length");
await wait(30000);
result.reducedMotion = { drawsIn30s: (await run("window.__sky.draws.length")) - reducedStart };
await ws.send("Emulation.setEmulatedMedia", { features: [] });

// Forced colours: the sky is not drawn.
await ws.send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
await wait(500);
result.forcedColours = { canvasDisplay: await run(`getComputedStyle(document.querySelector("canvas.stars")).display`) };
await ws.send("Emulation.setEmulatedMedia", { features: [] });

ws.close();
child.kill();
console.log(JSON.stringify(result, null, 2));
process.exit(0);
