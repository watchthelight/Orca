// <wtl> project: orca | file: scripts/motion/dial-profile.mjs | author: watchthelight </wtl>
// Where the sun dial (apps/desktop/src/chrome/Sundial.svelte) spends its frames, read from the
// browser's own trace through a debugging port (docs/design/sun-dial-frames.md).
//
//   node scripts/motion/dial-profile.mjs <address:port> <folder> [case ...]
//
// The port is the one of a debug build of Orca (`ORCA_DEV_DEBUG_PORT`). Cases: gpu, idle, open,
// close, drag, dusk, throw, hand, reach, look. Without one, the first seven.
//
// - gpu asks the browser what draws: the graphics adapters it found, which one it uses, and
//   which of compositing, rasterization and canvas run on the adapter and which in software.
// - The others record a trace while the dial does one thing, and count from it: the frames the
//   browser presented and the ones it dropped, the time between presented frames, and what the
//   page's main thread did in every frame (script, style, layout, painting).
//
// - hand turns the sun with a hand that trembles, a quarter of the ring in two seconds and half
//   of it in 1.3, and compares the way the pointer went with the way the sun was drawn, frame
//   by frame: how rough each was, how far the sun was behind, whether the sky changed on
//   every frame the sun moved, and how long the sun took to stand still after the release.
// - reach checks that the sky's colours, which are not inherited (styles/tokens.css), get from
//   the root to every element that draws with them.
// - look writes a picture of the window with the sky held at seven times of day, the panel
//   shut and open, to compare two builds point for point.
//
// Nothing here reads the page's layout while it records: a probe that asks the page for a
// rectangle on every frame makes the page lay out on every frame, and would measure itself.
// The pointer is the page's own, sent through the port. No pointer moves on any desktop, no
// player is touched and no Pod is made.
//
// Switches, all from the environment:
// - DIAL_TRACE_MORE: more trace categories, comma separated (scripts/motion/dial-pipelines.mjs
//   wants gpu.dawn and the two skia ones it names).
// - DIAL_UNREHEARSED=1: do not wait for the dial's unseen rehearsal before a case.
// - DIAL_OPEN_AT: the time of day, in minutes, the sky is held at for open and close.
// - DIAL_POINTER_AWAY=1: the pointer leaves the button after it pressed it.
// - DIAL_STYLE: a style sheet put on the page before a case, for an experiment.
// - DIAL_EVAL: script run in the page before a case. DIAL_DUMP: an expression whose value at a
//   case's end is written to <folder>/<case>.dump.json.
//
// The traces go to the folder as <case>.trace.json and the folder stays outside the
// repository: a trace names every process and file path of the computer it was taken on.
// Prints one JSON object.
import { mkdirSync, writeFileSync } from "node:fs";

const [at, out, ...named] = process.argv.slice(2);
if (at === undefined || out === undefined) {
  console.error("usage: node scripts/motion/dial-profile.mjs <address:port> <folder> [case ...]");
  process.exit(2);
}
const ALL = ["gpu", "idle", "open", "close", "drag", "dusk", "throw"];
const LOOK_AT = [540, 720, 1020, 1100, 1140, 1320, 390];
const cases = named.length === 0 ? ALL : named;
mkdirSync(out, { recursive: true });

const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const version = await (await fetch(`http://${at}/json/version`)).json();
const socket = new WebSocket(version.webSocketDebuggerUrl);
let lastId = 0;
const waiting = new Map();
const listeners = new Map();
socket.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.id !== undefined) waiting.get(message.id)?.(message);
  else listeners.get(message.method)?.(message.params);
});
await new Promise((open) => socket.addEventListener("open", open));
const call = (method, params = {}, sessionId = undefined) =>
  new Promise((resolve, reject) => {
    lastId += 1;
    waiting.set(lastId, (message) =>
      message.error ? reject(new Error(`${method}: ${message.error.message}`)) : resolve(message.result),
    );
    socket.send(JSON.stringify({ id: lastId, method, params, sessionId }));
  });

const { targetInfos } = await call("Target.getTargets");
const target = targetInfos.find(
  (one) => one.type === "page" && (one.url.includes("tauri.localhost") || one.url.includes("localhost:14")),
);
if (target === undefined) throw new Error("no Orca page behind that port");
const { sessionId } = await call("Target.attachToTarget", { targetId: target.targetId, flatten: true });
const send = (method, params = {}) => call(method, params, sessionId);
async function value(expression) {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails !== undefined) {
    throw new Error(result.exceptionDetails.exception?.description ?? "the page threw");
  }
  return result.result.value;
}

const mouse = (type, x, y, buttons) =>
  send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons, clickCount: 1, pointerType: "mouse" });
const middleOf = (selector) =>
  value(`(() => { const b = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
    return { x: b.x + b.width / 2, y: b.y + b.height / 2, w: b.width }; })()`);
async function pressButton() {
  const { x, y } = await middleOf(".sundial__button");
  await mouse("mouseMoved", x, y, 0);
  await mouse("mousePressed", x, y, 1);
  await mouse("mouseReleased", x, y, 0);
  // A pointer that rests on the button brings its tooltip after a moment, which is a window
  // of its own and drawn in its own way. `DIAL_POINTER_AWAY=1` takes the pointer off at once.
  if (process.env.DIAL_POINTER_AWAY === "1") await mouse("mouseMoved", x - 420, y + 320, 0);
}
const openness = () => value(`document.querySelector(".sundial").style.getPropertyValue("--p")`);
async function settle(wanted) {
  for (let i = 0; i < 60; i += 1) {
    await wait(50);
    if ((await openness()) === wanted) return;
  }
  throw new Error(`the panel did not come to ${wanted}`);
}

/** The time between two frames the page is offered, measured while nothing moves. */
const refresh = () =>
  value(`new Promise((done) => {
    const times = [];
    const tick = (now) => {
      times.push(now);
      if (times.length < 121) requestAnimationFrame(tick);
      else {
        const gaps = times.slice(1).map((t, i) => t - times[i]).sort((a, b) => a - b);
        done(gaps[Math.floor(gaps.length / 2)]);
      }
    };
    requestAnimationFrame(tick);
  })`);

const CATEGORIES = [
  "devtools.timeline",
  "disabled-by-default-devtools.timeline",
  "disabled-by-default-devtools.timeline.frame",
  "blink.user_timing",
  "benchmark",
  "cc",
  "viz",
  "gpu",
  "input",
  "latencyInfo",
  // More, for a question about one process: `DIAL_TRACE_MORE=skia.gpu,toplevel`.
  ...(process.env.DIAL_TRACE_MORE ?? "").split(",").filter((name) => name !== ""),
];

/** Records a trace of every process of the browser while `act` runs. The page marks where the
 * action begins and ends, and only what lies between the marks is counted. */
async function traced(name, act) {
  const events = [];
  listeners.set("Tracing.dataCollected", (params) => events.push(...params.value));
  const complete = new Promise((done) => listeners.set("Tracing.tracingComplete", done));
  await call("Tracing.start", {
    transferMode: "ReportEvents",
    traceConfig: { recordMode: "recordAsMuchAsPossible", includedCategories: CATEGORIES },
  });
  await wait(300);
  await value(`performance.mark("dial-begin")`);
  const told = await act();
  await value(`performance.mark("dial-end")`);
  if (process.env.DIAL_DUMP !== undefined) {
    writeFileSync(`${out}/${name}.dump.json`, JSON.stringify(await value(process.env.DIAL_DUMP)));
  }
  await wait(300);
  await call("Tracing.end");
  await complete;
  writeFileSync(`${out}/${name}.trace.json`, JSON.stringify({ traceEvents: events }));
  return { told, events };
}

const result = { browser: version.Browser, userAgent: version["User-Agent"] };

if (cases.includes("gpu")) {
  const info = await call("SystemInfo.getInfo");
  result.gpu = {
    devices: info.gpu.devices.map((d) => ({
      vendor: d.vendorString,
      device: d.deviceString,
      driver: d.driverVersion,
      vendorId: d.vendorId,
      deviceId: d.deviceId,
    })),
    features: info.gpu.featureStatus,
    workarounds: info.gpu.driverBugWorkarounds,
    aux: info.gpu.auxAttributes,
    model: info.modelName,
  };
  writeFileSync(`${out}/gpu.json`, JSON.stringify(info, null, 1));
}

await send("Page.enable");
await send("Page.bringToFront").catch(() => {});
result.page = await value(`({
  dpr: devicePixelRatio, inner: [innerWidth, innerHeight], screen: [screen.width, screen.height],
  at: [screenX, screenY], visible: document.visibilityState,
  lessMotion: matchMedia("(prefers-reduced-motion: reduce)").matches,
  held: localStorage.getItem("sky.held"), live: localStorage.getItem("sky.live"),
  sky: document.documentElement.dataset.sky ?? null,
})`);
result.refreshMs = await refresh();
result.traces = {};

/** Turns the sun round the ring from where it stands: `turns` of the ring in `took`
 * milliseconds, eased at both ends. Every move is sent as soon as the page took the one
 * before, so the page gets one for every frame it draws, at the place a hand would be then. */
async function turnSun(turns, took, release = "rest") {
  const face = await middleOf(".sundial__face");
  const sun = await middleOf(".sundial__sun");
  const radius = Math.hypot(sun.x - face.x, sun.y - face.y);
  const start = Math.atan2(sun.x - face.x, -(sun.y - face.y));
  const point = (angle) => [face.x + radius * Math.sin(angle), face.y - radius * Math.cos(angle)];
  await mouse("mouseMoved", sun.x, sun.y, 0);
  await mouse("mousePressed", sun.x, sun.y, 1);
  const began = performance.now();
  let moves = 0;
  for (;;) {
    const t = Math.min(1, (performance.now() - began) / took);
    // A throw ends at full speed: it only eases in.
    const eased = release === "throw" ? t * t : t * t * (3 - 2 * t);
    const [x, y] = point(start + eased * turns * 2 * Math.PI);
    await mouse("mouseMoved", x, y, 1);
    moves += 1;
    if (t >= 1) break;
  }
  const [x, y] = point(start + turns * 2 * Math.PI);
  await mouse("mouseReleased", x, y, 0);
  return { moves, perSecond: Math.round((moves / took) * 1000) };
}

async function atRest() {
  for (let i = 0; i < 80; i += 1) {
    if ((await value(`document.querySelector(".sundial").dataset.moving`)) === "rest") return;
    await wait(50);
  }
}

/** A hand that is not steady: the same way round as `turnSun` at an even speed, and every
 * report of the pointer up to `shake` pixels off it, on the grid of the display's pixels. The
 * page writes down every report of the pointer and, on every frame, where it drew the sun and
 * the sky's first colour. It reads the style it set itself, which lays nothing out. */
async function shakySun(turns, took, shake) {
  const face = await middleOf(".sundial__face");
  const sun = await middleOf(".sundial__sun");
  const dpr = await value("devicePixelRatio");
  const radius = Math.hypot(sun.x - face.x, sun.y - face.y);
  const start = Math.atan2(sun.x - face.x, -(sun.y - face.y));
  let seed = 20261214;
  const noise = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return (seed / 2 ** 32) * 2 - 1;
  };
  const grid = (v) => Math.round(v * dpr) / dpr;
  const point = (angle) => [
    grid(face.x + radius * Math.sin(angle) + shake * noise()),
    grid(face.y - radius * Math.cos(angle) + shake * noise()),
  ];
  await value(`(() => {
    const sun = document.querySelector(".sundial__sun");
    const root = document.documentElement;
    const log = (window.__hand = { moves: [], frames: [], up: null, on: true });
    window.addEventListener("pointermove", (e) => log.on && log.moves.push([e.timeStamp, e.clientX, e.clientY]), true);
    window.addEventListener("pointerup", (e) => (log.up = e.timeStamp), true);
    const tick = (now) => {
      if (!log.on) return;
      log.frames.push([now, sun.style.translate, root.style.getPropertyValue("--sun-light"), root.style.getPropertyValue("--sky-angle")]);
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  })()`);
  await mouse("mouseMoved", sun.x, sun.y, 0);
  await mouse("mousePressed", sun.x, sun.y, 1);
  const began = performance.now();
  for (;;) {
    const t = Math.min(1, (performance.now() - began) / took);
    const [x, y] = point(start + t * turns * 2 * Math.PI);
    await mouse("mouseMoved", x, y, 1);
    if (t >= 1) break;
  }
  const [x, y] = point(start + turns * 2 * Math.PI);
  await mouse("mouseReleased", x, y, 0);
  await atRest();
  await wait(200);
  const log = await value(`(() => { window.__hand.on = false; return window.__hand; })()`);

  // The sun's places lie on a circle in the panel's own measure. Its middle is fitted to them.
  const frames = log.frames
    .map(([t, place, sky, side]) => {
      const [px, py] = place.split(" ").map(Number.parseFloat);
      return { t, px, py, sky: sky + side };
    })
    .filter((f) => Number.isFinite(f.px));
  const n = frames.length;
  const mean = (list) => list.reduce((a, b) => a + b, 0) / Math.max(1, list.length);
  const mx = mean(frames.map((f) => f.px));
  const my = mean(frames.map((f) => f.py));
  let suu = 0, suv = 0, svv = 0, suuu = 0, svvv = 0, suvv = 0, svuu = 0;
  for (const f of frames) {
    const u = f.px - mx, v = f.py - my;
    suu += u * u; suv += u * v; svv += v * v; suuu += u * u * u; svvv += v * v * v; suvv += u * v * v; svuu += v * u * u;
  }
  const det = suu * svv - suv * suv;
  const uc = ((suuu + suvv) * svv - (svvv + svuu) * suv) / (2 * det);
  const vc = ((svvv + svuu) * suu - (suuu + suvv) * suv) / (2 * det);
  const cx = mx + uc, cy = my + vc;
  const ring = Math.sqrt(uc * uc + vc * vc + (suu + svv) / n);
  const unwrap = (angles) => {
    const out = [];
    let last = null, turnsDone = 0;
    for (const a of angles) {
      if (last !== null) {
        if (a - last > Math.PI) turnsDone -= 1;
        if (a - last < -Math.PI) turnsDone += 1;
      }
      last = a;
      out.push(a + turnsDone * 2 * Math.PI);
    }
    return out;
  };
  const sunAt = unwrap(frames.map((f) => Math.atan2(f.px - cx, -(f.py - cy))));
  const handAll = unwrap(log.moves.map(([, x, y]) => Math.atan2(x - face.x, -(y - face.y))));
  // The hand on each frame: its last report before the frame.
  let k = 0;
  const handAt = frames.map((f) => {
    while (k + 1 < log.moves.length && log.moves[k + 1][0] <= f.t) k += 1;
    return log.moves.length === 0 || log.moves[k][0] > f.t ? null : handAll[k];
  });
  // Both in pixels of the window along the ring. The ring as drawn is `radius` there.
  const firstHeld = handAt.findIndex((h) => h !== null);
  const lastHeld = frames.findLastIndex((f) => f.t <= log.up);
  const span = (list) => list.slice(firstHeld, lastHeld + 1);
  const px = (angles) => angles.map((a) => a * radius);
  const steps = (list) => list.slice(1).map((v, i) => v - list[i]);
  const rms = (list) => Math.sqrt(mean(list.map((v) => v * v)));
  const sunPx = px(span(sunAt));
  const handPx = px(span(handAt));
  const sunStep = steps(sunPx), handStep = steps(handPx);
  const way = Math.sign(turns);
  const behind = handPx.map((h, i) => (h - sunPx[i]) * way);
  const middle = behind.slice(Math.floor(behind.length / 4), Math.ceil((behind.length * 3) / 4));
  const speed = (Math.abs(turns) * 2 * Math.PI * radius) / (took / 1000);
  const moved = frames.slice(1).map((f, i) => f.px !== frames[i].px || f.py !== frames[i].py);
  const skyMoved = frames.slice(1).map((f, i) => f.sky !== frames[i].sky);
  const after = frames.filter((f) => f.t > log.up);
  const lastMove = moved.lastIndexOf(true);
  const round = (v, d = 2) => Math.round(v * 10 ** d) / 10 ** d;
  return {
    pixelsPerSecond: round(speed, 0),
    shakePx: shake,
    reports: log.moves.length,
    frames: lastHeld - firstHeld + 1,
    ringPx: round(radius, 1),
    ringFitted: round(ring, 1),
    // How uneven the travel is from one frame to the next: 0 for an even turn.
    handRoughPx: round(rms(steps(handStep))),
    sunRoughPx: round(rms(steps(sunStep))),
    // Frames in which it went backward against the turn.
    handBackward: handStep.filter((d) => d * way < -0.01).length,
    sunBackward: sunStep.filter((d) => d * way < -0.01).length,
    behindPx: { middle: round(mean(middle)), most: round(Math.max(...behind)) },
    behindMs: round((mean(middle) / speed) * 1000, 0),
    framesSunMoved: moved.filter(Boolean).length,
    framesSkyChanged: skyMoved.filter(Boolean).length,
    framesSunMovedSkyDidNot: moved.filter((m, i) => m && !skyMoved[i]).length,
    stillAfterReleaseMs: lastMove < 0 || after.length === 0 ? 0 : round(Math.max(0, frames[lastMove + 1].t - log.up), 0),
  };
}

/** Puts the sun at a time of day and holds the sky there, as a hand that let go would. */
async function holdAt(minutes) {
  await value(`localStorage.setItem("sky.held", "${minutes}")`);
  await value(`window.__left = true`);
  await send("Page.reload");
  for (let i = 0; i < 100; i += 1) {
    await wait(100);
    const there = await value(`window.__left !== true && document.querySelector(".sundial__button") !== null`).catch(
      () => false,
    );
    if (there === true) break;
  }
  await wait(900);
  // A question about what one part costs: `DIAL_STYLE=".sundial__ring{display:none}"` adds a
  // style sheet to the page before anything is measured.
  if (process.env.DIAL_STYLE !== undefined) {
    // A sheet made by script: the release pages' policy does not take a style element.
    await value(`(() => { const sheet = new CSSStyleSheet(); sheet.replaceSync(${JSON.stringify(process.env.DIAL_STYLE)}); document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet]; })()`);
  }
  await rehearsed();
  // And a question the page has to answer itself: `DIAL_EVAL` is run in the page here, and
  // what `DIAL_DUMP` evaluates to when a case ends is written to <folder>/<case>.dump.json.
  if (process.env.DIAL_EVAL !== undefined) await value(process.env.DIAL_EVAL);
}

/** Waits until the dial has drawn itself once unseen (chrome/Sundial.svelte, "The rehearsal"),
 * which it does a moment after every load. `DIAL_UNREHEARSED=1` does not wait: the case then
 * begins before the rehearsal has, as it would under a hand that is quicker than it. */
async function rehearsed() {
  if (process.env.DIAL_UNREHEARSED === "1") return;
  for (let i = 0; i < 150; i += 1) {
    const state = await value(`document.querySelector(".sundial")?.dataset.rehearsed ?? "none"`).catch(() => "none");
    // A build from before the rehearsal says nothing.
    if (state === "true" || state === "none") break;
    await wait(100);
  }
  await wait(300);
}

const before = result.page.held;
if ((await openness()) === "1") {
  await pressButton();
  await settle("0");
}

if (cases.includes("idle")) {
  // Nothing moves, and the page asks for every frame: what a frame costs before the dial.
  const { told } = await traced("idle", async () => {
    await value(`new Promise((done) => { let n = 0; const tick = () => (++n < 240 ? requestAnimationFrame(tick) : done()); requestAnimationFrame(tick); })`);
    return {};
  });
  result.traces.idle = told;
}

if (cases.includes("open") || cases.includes("close")) {
  // `DIAL_OPEN_AT=0` opens it at midnight, on the ground of glass.
  await holdAt(Number(process.env.DIAL_OPEN_AT ?? "540"));
  const opened = await traced("open", async () => {
    await pressButton();
    await settle("1");
    return {};
  });
  result.traces.open = opened.told;
  await wait(400);
  const closed = await traced("close", async () => {
    await pressButton();
    await settle("0");
    return {};
  });
  result.traces.close = closed.told;
}

for (const [name, from, turns, took, release] of [
  // Once and a quarter round in four seconds, from nine in the morning: the blue day, dusk,
  // the night with its stars, dawn, and on to noon.
  ["drag", 540, 1.25, 4000, "rest"],
  // An hour and a half through dusk in four seconds: the foreground changes twice here.
  ["dusk", 1020, 1.5 / 24, 4000, "rest"],
  // Thrown: a third of the ring in 600 ms and let go at speed. The sun runs on by itself.
  ["throw", 540, 1 / 3, 600, "throw"],
]) {
  if (!cases.includes(name)) continue;
  await holdAt(from);
  await pressButton();
  await settle("1");
  await wait(400);
  const run = await traced(name, async () => {
    const told = await turnSun(turns, took, release);
    // A sun that was thrown runs on, and one that follows the hand comes to it: the trace
    // ends when it stands still.
    await atRest();
    return told;
  });
  result.traces[name] = run.told;
  await pressButton();
  await settle("0");
}

if (cases.includes("hand")) {
  result.hand = {};
  for (const [name, turns, took] of [
    ["quarterInTwoSeconds", 0.25, 2000],
    ["halfIn1300", 0.5, 1300],
  ]) {
    await holdAt(540);
    await pressButton();
    await settle("1");
    await wait(400);
    result.hand[name] = await shakySun(turns, took, 2.5);
    await pressButton();
    await settle("0");
  }
}

if (cases.includes("reach")) {
  // Eight in the evening: every colour of the sky is far from the one it starts with.
  await holdAt(1200);
  await wait(2600);
  result.reach = await value(`(() => {
    const names = ["--sun-light", "--sun-pale", "--sun-ivory", "--sun-apricot", "--sun-peach", "--sun-blush",
      "--sky-angle", "--sky-backing", "--art-ground", "--stars"];
    const need = {
      "body": names,
      "#app": ["--sky-backing", "--art-ground", "--stars"],
      ".app": ["--sky-backing", "--art-ground", "--stars"],
      ".app__backing": ["--sky-backing", "--art-ground"],
      ".stars": ["--stars"],
      ".stars > circle": ["--stars"],
      ".backdrop": ["--art-ground"],
    };
    const root = getComputedStyle(document.documentElement);
    // An element that asks for nothing shows what a broken chain would give.
    const stray = document.createElement("i");
    document.body.append(stray);
    const start = getComputedStyle(stray);
    const out = { set: {}, same: [], missing: [], broken: [], atStart: [] };
    for (const name of names) {
      out.set[name] = root.getPropertyValue(name);
      if (root.getPropertyValue(name) === start.getPropertyValue(name)) out.atStart.push(name);
    }
    for (const [selector, list] of Object.entries(need)) {
      const one = document.querySelector(selector);
      if (one === null) { out.missing.push(selector); continue; }
      const style = getComputedStyle(one);
      for (const name of list) {
        (style.getPropertyValue(name) === root.getPropertyValue(name) ? out.same : out.broken).push(selector + " " + name);
      }
    }
    stray.remove();
    out.light = getComputedStyle(document.body).backgroundImage;
    return out;
  })()`);
}

if (cases.includes("look")) {
  // `DIAL_LOOK_SCALE=1.5` takes the pictures as a display at that scale would show them.
  const lookScale = Number(process.env.DIAL_LOOK_SCALE ?? "0");
  if (lookScale > 0) {
    await send("Emulation.setDeviceMetricsOverride", { width: 1100, height: 740, deviceScaleFactor: lookScale, mobile: false });
    await wait(600);
  }
  for (const minutes of LOOK_AT) {
    await holdAt(minutes);
    await wait(2600);
    for (const state of ["shut", "open"]) {
      if (state === "open") {
        await pressButton();
        await settle("1");
        await wait(500);
      }
      const shot = await send("Page.captureScreenshot", { format: "png" });
      writeFileSync(`${out}/look-${minutes}-${state}.png`, Buffer.from(shot.data, "base64"));
    }
    await pressButton();
    await settle("0");
  }
}

// The page is left as it was found.
await value(before === null ? `localStorage.removeItem("sky.held")` : `localStorage.setItem("sky.held", ${JSON.stringify(before)})`);
await send("Page.reload");
await wait(600);

writeFileSync(`${out}/run.json`, JSON.stringify(result, null, 1));
console.log(JSON.stringify(result, null, 1));
socket.close();
