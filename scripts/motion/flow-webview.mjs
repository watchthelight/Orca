// <wtl> project: orca | file: scripts/motion/flow-webview.mjs | author: watchthelight </wtl>
// The way from Home (or Join) into a Pod, recorded in the WebView2 of the test machine. The
// same cases as scripts/motion/flow.js, driven through the debugging port of the laboratory
// build that scripts/vm/vm-open.ps1 opened there:
//
//   node scripts/motion/flow-webview.mjs <address:port> <folder for the pictures>
//
// Each case runs twice. Once it only reads, on every animation frame, how opaque the screen
// that leaves and the one that arrives are, how much either is blurred and how far apart the
// frames came: that is the timing, undisturbed. Once more it records the pictures the browser
// presents (its screencast), named <case>-<ms since the press>.jpg. One case runs with every
// animation at a tenth of its speed, where the pictures are a frame-by-frame look.
// Prints one JSON object. The Pod is made up (`flow=<ms>`, lab/Lab.svelte): every result is
// Passed simulation at best. Nothing opens or moves on the computer this script runs on.
import { mkdirSync, writeFileSync } from "node:fs";

const [at, out] = process.argv.slice(2);
if (at === undefined || out === undefined) {
  console.error("usage: node scripts/motion/flow-webview.mjs <address:port> <folder>");
  process.exit(2);
}
mkdirSync(out, { recursive: true });

const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const list = await (await fetch(`http://${at}/json`)).json();
const target = list.find((one) => one.type === "page" && one.url.includes("tauri.localhost"));
if (target === undefined) throw new Error("no Orca page behind that port");
const origin = new URL(target.url).origin;

const socket = new WebSocket(target.webSocketDebuggerUrl);
let lastId = 0;
const waiting = new Map();
const listeners = new Map();
socket.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.id !== undefined) waiting.get(message.id)?.(message);
  else listeners.get(message.method)?.(message.params);
});
await new Promise((open) => socket.addEventListener("open", open));
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    lastId += 1;
    waiting.set(lastId, (message) => (message.error ? reject(new Error(`${method}: ${message.error.message}`)) : resolve(message.result)));
    socket.send(JSON.stringify({ id: lastId, method, params }));
  });
async function value(expression) {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails !== undefined) throw new Error(result.exceptionDetails.exception?.description ?? "the page threw");
  return result.result.value;
}

await send("Page.enable");
await send("Animation.enable");

async function open(query) {
  await send("Page.navigate", { url: `${origin}/index.html?${query}` });
  for (let i = 0; i < 100; i += 1) {
    await wait(100);
    if (await value(`document.querySelector(".home__action, .middle__action") !== null`).catch(() => false)) break;
  }
  await wait(700);
}

const centerOf = (find) =>
  value(`(() => { const e = ${find}; const b = e.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`);
async function press(find) {
  const { x, y } = await centerOf(find);
  const mouse = (type, buttons) => send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons, clickCount: 1, pointerType: "mouse" });
  await mouse("mouseMoved", 0);
  await mouse("mousePressed", 1);
  await mouse("mouseReleased", 0);
}
const create = () => press(`document.querySelector(".home__action")`);
const buttonSaying = (word) => `[...document.querySelectorAll("button")].find((one) => one.textContent.trim() === ${JSON.stringify(word)})`;

const WATCH = `(() => {
  window.__frames = [];
  const began = performance.now();
  const read = () => {
    const top = [...document.querySelector(".screens").children];
    window.__frames.push({
      at: Math.round((performance.now() - began) * 10) / 10,
      screens: top.map((one) => ({
        opacity: Number(getComputedStyle(one).opacity).toFixed(2),
        inert: one.inert,
        blur: (() => {
          const soft = one.querySelector(".home__stack, .middle__column, .invite, .join");
          const filter = soft === null ? "none" : getComputedStyle(soft).filter;
          return filter === "none" ? 0 : Number(/blur\\(([\\d.]+)px\\)/.exec(filter)?.[1] ?? 0);
        })(),
        what: one.querySelector(".pod") ? "pod" : one.querySelector(".home") ? "home" : one.querySelector(".join") ? "join" : "other",
      })),
      label: document.querySelector(".home__action .swap, .middle__action .swap")?.textContent.trim().replace(/\\s+/g, " ") ?? null,
    });
    window.__watching = requestAnimationFrame(read);
  };
  read();
  return Date.now();
})()`;

function summary(read) {
  const gaps = read.slice(1).map((frame, index) => Math.round((frame.at - read[index].at) * 10) / 10);
  const sorted = [...gaps].sort((a, b) => a - b);
  const median = sorted[Math.floor(sorted.length / 2)] ?? 0;
  const onShow = (frame) => frame.screens.reduce((sum, one) => sum + Number(one.opacity), 0);
  const crossing = read.filter((frame) => frame.screens.length > 1);
  const crossingGaps = crossing.slice(1).map((frame, index) => Math.round((frame.at - crossing[index].at) * 10) / 10);
  return {
    framesRead: read.length,
    frameGapMedianMs: median,
    frameGapWorstMs: Math.max(0, ...gaps),
    framesOver1point5Refreshes: gaps.filter((gap) => gap > median * 1.5 + 1).length,
    // The frames while two screens were there: the only time anything is blurred.
    crossingFrames: crossing.length,
    crossingGapWorstMs: Math.max(0, ...crossingGaps),
    mostScreensAtOnce: Math.max(...read.map((frame) => frame.screens.length)),
    leastOnShow: Math.min(...read.map(onShow)).toFixed(2),
    mostBlurPx: Math.max(...read.flatMap((frame) => frame.screens.map((one) => one.blur))),
    labels: [...new Set(read.map((frame) => frame.label))],
    firstFrameWithThePod: read.find((frame) => frame.screens.some((one) => one.what === "pod"))?.at ?? null,
    podFullyThereAt: read.find((frame) => frame.screens.length === 1 && frame.screens[0].what === "pod" && frame.screens[0].opacity === "1.00")?.at ?? null,
    endsWith: read.at(-1).screens.map((one) => `${one.what}@${one.opacity}`),
    crossing: crossing.map((frame) => `${frame.at}: ${frame.screens.map((one) => `${one.what} ${one.opacity}${one.blur ? ` b${one.blur.toFixed(1)}` : ""}`).join(" | ")}`),
  };
}

/** One run of a case: read the frames, and with `pictures` record what is presented. */
async function run(name, query, ms, act, { pictures = false, before = async () => {} } = {}) {
  await open(query);
  await before();
  const shots = [];
  if (pictures) {
    listeners.set("Page.screencastFrame", (frame) => {
      shots.push({ at: frame.metadata.timestamp * 1000, data: frame.data });
      void send("Page.screencastFrameAck", { sessionId: frame.sessionId });
    });
    await send("Page.startScreencast", { format: "jpeg", quality: 80, everyNthFrame: 1 });
    await wait(250);
  }
  const pressed = await value(WATCH);
  await act();
  await wait(ms);
  const read = await value(`(cancelAnimationFrame(window.__watching), window.__frames)`);
  if (pictures) {
    await send("Page.stopScreencast");
    listeners.delete("Page.screencastFrame");
    for (const shot of shots.filter((one) => one.at >= pressed - 60)) {
      writeFileSync(`${out}/${name}-${String(Math.max(0, Math.round(shot.at - pressed))).padStart(4, "0")}.jpg`, Buffer.from(shot.data, "base64"));
    }
  }
  return { ...summary(read), pictures: pictures ? shots.filter((one) => one.at >= pressed - 60).length : undefined };
}

/** A case, read and then recorded. The numbers are from the run without the recording. */
async function both(name, query, ms, act, options = {}) {
  const read = await run(name, query, ms, act, options);
  const recorded = await run(name, query, ms, act, { ...options, pictures: true });
  return { ...read, pictures: recorded.pictures };
}

const result = { engine: (await value("navigator.userAgent")).match(/Edg\/[\d.]+/)?.[0] ?? "unknown", refreshMs: null };

// A Pod that is there at once: nothing may show in between.
result.instant = await both("instant", "lab=home&flow=0", 900, create);
result.refreshMs = result.instant.frameGapMedianMs;
// One that takes less than the wait before anything is said (WAIT_MS, 180 ms).
result.quick = await both("quick", "lab=home&flow=120", 1000, create);
// A slow one: the button says Connecting, and the Pod then arrives.
result.slow = await both("slow", "lab=home&flow=900", 1900, create);
// One that fails: the screen stays, the label goes back, the reason shows.
result.failed = await both("failed", "lab=home&flow=fail&after=500", 1300, create);
result.failed.reason = await value(`document.querySelector("#home-failure")?.textContent.trim() ?? null`);
// One that never answers, cancelled.
result.cancelled = await both("cancelled", "lab=home&flow=never", 1500, async () => {
  await create();
  await wait(500);
  await press(buttonSaying("Cancel"));
});
result.cancelled.buttonsAfter = await value(`[...document.querySelectorAll(".home__action")].map((one) => one.textContent.trim().replace(/\\s+/g, " "))`);
// A change of mind while the Pod is still arriving: it leaves from where it stands.
result.interrupted = await both("interrupted", "lab=home&flow=0", 1100, async () => {
  await create();
  await wait(130);
  await value("window.__flow.leave()");
});
// The same way in from the code field.
result.joinSlow = await both("join-slow", "lab=join&flow=700", 1700, () => press(`document.querySelector(".middle__action")`), {
  before: () => value(`(() => { const field = document.querySelector("input.field"); field.value = "K7VX4P"; field.dispatchEvent(new Event("input", { bubbles: true })); })()`),
});
// Out of a Pod that plays over its cover: the screen and the window's tone change together.
result.leavePlaying = await both("leave", "lab=join&flow=0", 1200, () => value("window.__flow.leave()"), {
  before: async () => {
    await value(`(() => { const field = document.querySelector("input.field"); field.value = "K7VX4P"; field.dispatchEvent(new Event("input", { bubbles: true })); })()`);
    await press(`document.querySelector(".middle__action")`);
    await wait(1800);
  },
});
// Every animation at a tenth of its speed: the pictures are the frame-by-frame look.
await send("Animation.setPlaybackRate", { playbackRate: 0.1 });
result.slowed = await run("slowed", "lab=home&flow=0", 3400, create, { pictures: true });
await send("Animation.setPlaybackRate", { playbackRate: 1 });
// With less motion asked for: one cut, nothing in between.
await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
result.reducedMotion = await both("reduced", "lab=home&flow=0", 700, create);
await send("Emulation.setEmulatedMedia", { features: [] });

console.log(JSON.stringify(result, null, 1));
socket.close();
