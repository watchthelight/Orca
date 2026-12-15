// <wtl> project: orca | file: scripts/motion/sun-dial.mjs | author: watchthelight </wtl>
// The sun dial in the title bar (apps/desktop/src/chrome/Sundial.svelte,
// docs/design/sun-dial.md), driven and recorded through a debugging port: the button growing
// into the panel and back, the same turned round half way, and the sun taken by the pointer
// and turned round the ring while the sky follows.
//
//   node scripts/motion/sun-dial.mjs <address:port> <folder for the pictures> [case ...]
//
// The port is the one of a debug build of Orca (scripts/vm/vm-open.ps1 prints it for the test
// machine) or of a browser that has the development pages open. The pointer is the page's
// own, sent through the port: no pointer moves on any desktop. Cases: stills, morph, turn,
// drag, keys, dusk, fade, ink, read, fit. Without one, all of them. With `less-motion` among them
// the page is told that Windows was asked for less motion, and the cases run like that.
//
// Each moving case reads, on every animation frame, how far the panel is open, where the sun
// is drawn, and the sky's colours, and it records the pictures the browser presents (its
// screencast) as <case>-<ms>.jpg. Prints one JSON object. The players are not touched and no
// Pod is made: this measures drawing only.
import { mkdirSync, writeFileSync } from "node:fs";

const [at, out, ...named] = process.argv.slice(2);
const lessMotion = named.includes("less-motion");
const asked = named.filter((name) => name !== "less-motion");
if (at === undefined || out === undefined) {
  console.error("usage: node scripts/motion/sun-dial.mjs <address:port> <folder> [case ...]");
  process.exit(2);
}
const cases = asked.length === 0 ? ["stills", "morph", "turn", "drag", "keys", "dusk", "fade", "ink", "read", "fit"] : asked;
mkdirSync(out, { recursive: true });

const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const list = await (await fetch(`http://${at}/json`)).json();
const target = list.find(
  (one) => one.type === "page" && (one.url.includes("tauri.localhost") || one.url.includes("localhost:14")),
);
if (target === undefined) throw new Error("no Orca page behind that port");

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
    waiting.set(lastId, (message) =>
      message.error ? reject(new Error(`${method}: ${message.error.message}`)) : resolve(message.result),
    );
    socket.send(JSON.stringify({ id: lastId, method, params }));
  });
async function value(expression) {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails !== undefined) {
    throw new Error(result.exceptionDetails.exception?.description ?? "the page threw");
  }
  return result.result.value;
}

await send("Page.enable");
if (lessMotion) {
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
}

/** Starts the page again with nothing held, so every case begins from the same sky. */
async function fresh(held = null) {
  await value(
    held === null ? `localStorage.removeItem("sky.held")` : `localStorage.setItem("sky.held", "${held}")`,
  );
  // The page that is left is marked, so that it is not taken for the one that comes.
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
}

/** Presses the button and waits until the panel is all the way open. A panel that did not open
 * ends the run: nothing measured after that would be the dial's. */
async function openPanel() {
  await pressButton();
  for (let i = 0; i < 40; i += 1) {
    await wait(50);
    const p = await value(`document.querySelector(".sundial").style.getPropertyValue("--p")`);
    if (p === "1") return;
  }
  throw new Error("the panel did not open");
}

const mouse = (type, x, y, buttons) =>
  send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons, clickCount: 1, pointerType: "mouse" });
async function press(x, y) {
  await mouse("mouseMoved", x, y, 0);
  await mouse("mousePressed", x, y, 1);
  await mouse("mouseReleased", x, y, 0);
}
const middleOf = (selector) =>
  value(`(() => { const b = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
    return { x: b.x + b.width / 2, y: b.y + b.height / 2, w: b.width }; })()`);
const pressButton = async () => {
  const { x, y } = await middleOf(".sundial__button");
  await press(x, y);
};

async function still(name) {
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(`${out}/${name}.png`, Buffer.from(data, "base64"));
}

// What is read on every frame: how open the panel is, where the sun and the plate are drawn,
// and the sky.
const WATCH = `(() => {
  cancelAnimationFrame(window.__watching);
  window.__frames = [];
  const began = performance.now();
  const dial = document.querySelector(".sundial");
  const sun = document.querySelector(".sundial__sun");
  const plate = document.querySelector(".sundial__plate");
  const read = () => {
    const s = sun.getBoundingClientRect();
    const q = plate.getBoundingClientRect();
    const body = getComputedStyle(document.body);
    window.__frames.push({
      at: Math.round((performance.now() - began) * 10) / 10,
      p: Number(dial.style.getPropertyValue("--p")),
      sun: [Math.round((s.x + s.width / 2) * 100) / 100, Math.round((s.y + s.height / 2) * 100) / 100],
      plate: [Math.round(q.width * 100) / 100, Math.round(Number(getComputedStyle(plate).opacity) * 100) / 100],
      sky: body.getPropertyValue("--sun-ivory").trim(),
      fg: body.getPropertyValue("--fg").trim(),
      night: document.documentElement.dataset.sky ?? null,
      minutes: Number(sun.getAttribute("aria-valuenow")),
    });
    window.__watching = requestAnimationFrame(read);
  };
  read();
  return true;
})()`;
const frames = async () => {
  const read = await value(`(() => { cancelAnimationFrame(window.__watching); return window.__frames; })()`);
  return read;
};

let casting = null;
listeners.set("Page.screencastFrame", (params) => {
  void send("Page.screencastFrameAck", { sessionId: params.sessionId });
  if (casting === null) return;
  const ms = Math.round((params.metadata.timestamp - casting.began) * 1000);
  writeFileSync(`${out}/${casting.name}-${String(Math.max(0, ms)).padStart(5, "0")}.jpg`, Buffer.from(params.data, "base64"));
  casting.count += 1;
});
async function cast(name) {
  casting = { name, began: Date.now() / 1000, count: 0 };
  await send("Page.startScreencast", { format: "jpeg", quality: 90, everyNthFrame: 1 });
}
async function uncast() {
  await send("Page.stopScreencast");
  const count = casting?.count ?? 0;
  casting = null;
  return count;
}

const rgb = (text) => {
  const hex = /^#([0-9a-f]{6})$/i.exec(text);
  if (hex !== null) {
    const n = parseInt(hex[1], 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }
  // A colour on its way between two is reported in a colour space's own numbers, 0 to 1.
  const numbers = (text.match(/-?[\d.]+(?:e-?\d+)?/g) ?? []).slice(0, 3).map(Number);
  return /^rgb/.test(text) ? numbers : numbers.map((one) => one * 255);
};
const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

function gaps(read) {
  const all = read.slice(1).map((frame, index) => Math.round((frame.at - read[index].at) * 10) / 10);
  const sorted = [...all].sort((a, b) => a - b);
  const median = sorted[Math.floor(sorted.length / 2)] ?? 0;
  return {
    framesRead: read.length,
    frameGapMedianMs: median,
    frameGapWorstMs: Math.max(0, ...all),
    framesOver1point5Refreshes: all.filter((gap) => gap > median * 1.5 + 1).length,
  };
}

/** The largest change of `p` from one frame to the next, and the frames it took to settle. */
function opening(read) {
  const steps = read.slice(1).map((frame, index) => Math.abs(frame.p - read[index].p));
  const moving = read.filter((frame, index) => index > 0 && frame.p !== read[index - 1].p);
  return {
    largestStepOfP: Math.round(Math.max(0, ...steps) * 1000) / 1000,
    movedForMs: moving.length === 0 ? 0 : Math.round(moving[moving.length - 1].at - moving[0].at),
    highestP: Math.max(...read.map((frame) => frame.p)),
    lowestP: Math.min(...read.map((frame) => frame.p)),
    plateWidthFromTo: [read[0].plate[0], read[read.length - 1].plate[0]],
  };
}

const results = lessMotion ? { lessMotion: true } : {};

if (cases.includes("stills")) {
  await fresh();
  await still("rest");
  await pressButton();
  await wait(1200);
  await still("open");
  // Every third hour round the ring, held, so that each still is a sky at rest.
  for (const hour of [9, 12, 15, 17, 18, 19, 21, 0, 6]) {
    await fresh(hour * 60);
    await pressButton();
    await wait(1200);
    await still(`held-${String(hour).padStart(2, "0")}`);
  }
  await fresh();
  results.stills = "written";
}

if (cases.includes("morph")) {
  await fresh();
  await value(WATCH);
  await cast("open");
  await wait(120);
  await pressButton();
  await wait(1100);
  const opened = await frames();
  const openShots = await uncast();
  await value(WATCH);
  await cast("close");
  await wait(120);
  await pressButton();
  await wait(900);
  const closed = await frames();
  const closeShots = await uncast();
  results.morph = {
    open: { ...gaps(opened), ...opening(opened), pictures: openShots },
    close: { ...gaps(closed), ...opening(closed), pictures: closeShots },
  };
}

if (cases.includes("turn")) {
  // Turned round half way: pressed to open, pressed again 130 ms later, and again 130 ms on.
  await fresh();
  await value(WATCH);
  await cast("turn");
  await wait(120);
  await pressButton();
  await wait(130);
  await pressButton();
  await wait(130);
  await pressButton();
  await wait(1100);
  const read = await frames();
  const pictures = await uncast();
  await pressButton();
  await wait(700);
  results.turn = { ...gaps(read), ...opening(read), pictures };
}

if (cases.includes("drag")) {
  await fresh();
  await openPanel();
  await wait(200);
  const face = await middleOf(".sundial__face");
  const sun = await middleOf(".sundial__sun");
  const radius = Math.hypot(sun.x - face.x, sun.y - face.y);
  const start = Math.atan2(sun.x - face.x, -(sun.y - face.y));
  await value(WATCH);
  await cast("drag");
  await wait(150);
  await mouse("mouseMoved", sun.x, sun.y, 0);
  await mouse("mousePressed", sun.x, sun.y, 1);
  // Once round the ring and a quarter more in four seconds, with the pointer a little off
  // the ring as a hand is, easing in and out as a hand does.
  const turns = 1.25;
  const took = 4000;
  const began = Date.now();
  const pointer = [];
  for (;;) {
    const t = Math.min(1, (Date.now() - began) / took);
    const eased = t * t * (3 - 2 * t);
    const angle = start + eased * turns * 2 * Math.PI;
    const reach = radius + 9 * Math.sin(t * 9);
    const x = face.x + reach * Math.sin(angle);
    const y = face.y - reach * Math.cos(angle);
    await mouse("mouseMoved", x, y, 1);
    pointer.push({ angle });
    if (t >= 1) break;
    await wait(4);
  }
  const end = start + turns * 2 * Math.PI;
  await mouse("mouseReleased", face.x + radius * Math.sin(end), face.y - radius * Math.cos(end), 0);
  await wait(500);
  const read = await frames();
  const pictures = await uncast();
  await still("drag-end");

  const held = read.filter((frame) => frame.sky !== read[0].sky || frame.minutes !== read[0].minutes);
  const steps = read.slice(1).map((frame, index) => apart(rgb(frame.sky), rgb(read[index].sky)));
  const moved = read.slice(1).filter((frame, index) => frame.minutes !== read[index].minutes).length;
  const skies = new Set(read.map((frame) => frame.sky)).size;
  // How far the sun is drawn from the ring's middle line: it must stay on it.
  const offRing = read.map((frame) => Math.abs(Math.hypot(frame.sun[0] - face.x, frame.sun[1] - face.y) - radius));
  results.drag = {
    ...gaps(read),
    pointerMoves: pointer.length,
    framesTheSunMovedIn: moved,
    differentSkies: skies,
    framesWithANewSky: steps.filter((step) => step > 0).length,
    largestSkyStepOf441: Math.round(Math.max(0, ...steps) * 10) / 10,
    sunOffTheRingWorstPx: Math.round(Math.max(...offRing) * 100) / 100,
    foregrounds: [...new Set(read.map((frame) => frame.night))],
    endedAtMinutes: read[read.length - 1].minutes,
    heldAfterwards: await value(`localStorage.getItem("sky.held")`),
    framesAfterTheFirstChange: held.length,
    pictures,
  };

  // Thrown: a quick quarter turn let go while moving. The sun runs on and comes to rest.
  const from = await middleOf(".sundial__sun");
  const a0 = Math.atan2(from.x - face.x, -(from.y - face.y));
  await value(WATCH);
  await mouse("mouseMoved", from.x, from.y, 0);
  await mouse("mousePressed", from.x, from.y, 1);
  const threw = Date.now();
  let a = a0;
  for (;;) {
    const t = Math.min(1, (Date.now() - threw) / 220);
    a = a0 + t * (Math.PI / 2);
    await mouse("mouseMoved", face.x + radius * Math.sin(a), face.y - radius * Math.cos(a), 1);
    if (t >= 1) break;
    await wait(4);
  }
  await mouse("mouseReleased", face.x + radius * Math.sin(a), face.y - radius * Math.cos(a), 0);
  const letGoAt = await value(`window.__frames[window.__frames.length - 1].at`);
  await wait(2200);
  const thrown = await frames();
  const after = thrown.filter((frame) => frame.at > letGoAt);
  const ran = after.filter((frame, index) => index > 0 && frame.minutes !== after[index - 1].minutes);
  const around = (to, fromMinutes) => ((to - fromMinutes + 2160) % 1440) - 720;
  results.thrown = {
    ...gaps(thrown),
    minutesAtLetGo: after[0]?.minutes ?? null,
    minutesAtRest: thrown[thrown.length - 1].minutes,
    ranOnMinutes: after.length === 0 ? 0 : around(thrown[thrown.length - 1].minutes, after[0].minutes),
    ranOnForMs: ran.length === 0 ? 0 : Math.round(ran[ran.length - 1].at - letGoAt),
    heldAfterwards: await value(`localStorage.getItem("sky.held")`),
  };

  // Given back: the button under the clock sends the sun to where the sky is by itself.
  await value(WATCH);
  await cast("back");
  const back = await middleOf(".sundial__back");
  await press(back.x, back.y);
  await wait(1500);
  const returned = await frames();
  const backPictures = await uncast();
  results.givenBack = {
    ...gaps(returned),
    minutesAtRest: returned[returned.length - 1].minutes,
    heldAfterwards: await value(`localStorage.getItem("sky.held")`),
    skyAttribute: returned[returned.length - 1].night,
    pictures: backPictures,
  };
  await pressButton();
  await wait(700);
}

if (cases.includes("keys")) {
  await fresh();
  const key = async (name, code) => {
    const text = name === "Enter" ? { text: "\r" } : {};
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: name, code: name, windowsVirtualKeyCode: code, ...text });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key: name, code: name, windowsVirtualKeyCode: code });
  };
  await value(`document.querySelector(".sundial__button").focus()`);
  await key("Enter", 13);
  await wait(1000);
  const focusOpen = await value(`document.activeElement?.className ?? null`);
  await key("ArrowRight", 39);
  await wait(900);
  const afterRight = await value(`document.querySelector(".sundial__sun").getAttribute("aria-valuetext")`);
  await key("PageUp", 33);
  await wait(900);
  const afterPage = await value(`document.querySelector(".sundial__sun").getAttribute("aria-valuetext")`);
  await key("Escape", 27);
  await wait(800);
  results.keys = {
    focusWhenOpen: focusOpen,
    afterArrowRight: afterRight,
    afterPageUp: afterPage,
    focusWhenClosed: await value(`document.activeElement?.className ?? null`),
    expanded: await value(`document.querySelector(".sundial__button").getAttribute("aria-expanded")`),
    panelInert: await value(`document.querySelector(".sundial__panel").inert`),
  };
  await fresh();
}

// What the two cases below read on every frame: the sky's middle colour, which foreground the
// page wears, and how well ink can be read on its ground (the contrast ratio of WCAG 2: 1 is
// none, 21 is black on white). `onSky` is the page's ink on the sky's middle colour. `onPlate`
// is the dial's clock on its panel, the panel's colour laid over the sky where it lets it through.
const READ = `(() => {
  cancelAnimationFrame(window.__reading);
  window.__read = [];
  const began = performance.now();
  const numbers = (text) => (text.match(/[\\d.]+/g) ?? []).map(Number);
  const light = (c) => {
    const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
    return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]);
  };
  const ratio = (a, b) => Math.round(((Math.max(light(a), light(b)) + 0.05) / (Math.min(light(a), light(b)) + 0.05)) * 10) / 10;
  const plate = document.querySelector(".sundial__plate");
  const clock = document.querySelector(".sundial__clock");
  const read = () => {
    const stops = getComputedStyle(document.body).backgroundImage.match(/rgba?\\([^)]*\\)/g) ?? [];
    const sky = numbers(stops[Math.floor(stops.length / 2)] ?? "rgb(0, 0, 0)");
    const ink = numbers(getComputedStyle(document.documentElement).getPropertyValue("--fg"));
    const ground = numbers(getComputedStyle(plate).backgroundColor);
    const through = ground[3] ?? 1;
    const under = [0, 1, 2].map((i) => ground[i] * through + sky[i] * (1 - through));
    window.__read.push({
      at: Math.round(performance.now() - began),
      sky: sky.slice(0, 3).map(Math.round).join(" "),
      wears: document.documentElement.dataset.sky ?? null,
      onSky: ratio(ink, sky),
      onPlate: ratio(numbers(getComputedStyle(clock).color), under),
    });
    window.__reading = requestAnimationFrame(read);
  };
  read();
  return true;
})()`;
const readings = () => value(`(() => { cancelAnimationFrame(window.__reading); return window.__read; })()`);
const lowest = (read, what) => read.reduce((least, frame) => (frame[what] < least[what] ? frame : least));

if (cases.includes("dusk")) {
  // The sun taken at five in the afternoon and turned to nine at night in about half a second:
  // through the place where the page changes its dark ink for the pale one. Nothing may be
  // unreadable on the way.
  await fresh(17 * 60);
  await openPanel();
  await wait(200);
  const face = await middleOf(".sundial__face");
  const sun = await middleOf(".sundial__sun");
  const radius = Math.hypot(sun.x - face.x, sun.y - face.y);
  const start = Math.atan2(sun.x - face.x, -(sun.y - face.y));
  await value(READ);
  await cast("dusk");
  await wait(150);
  await mouse("mouseMoved", sun.x, sun.y, 0);
  await mouse("mousePressed", sun.x, sun.y, 1);
  const began = Date.now();
  let angle = start;
  for (;;) {
    const t = Math.min(1, (Date.now() - began) / 550);
    angle = start + t * (Math.PI / 3);
    await mouse("mouseMoved", face.x + radius * Math.sin(angle), face.y - radius * Math.cos(angle), 1);
    if (t >= 1) break;
    await wait(4);
  }
  await wait(500);
  await mouse("mouseReleased", face.x + radius * Math.sin(angle), face.y - radius * Math.cos(angle), 0);
  await wait(500);
  const read = await readings();
  const pictures = await uncast();
  const changed = read.findIndex((frame) => frame.wears === "night");
  results.dusk = {
    framesRead: read.length,
    woreBefore: read[0].wears,
    woreAfter: read[read.length - 1].wears,
    clockOnPanelLowest: lowest(read, "onPlate"),
    clockOnPanelFirstAndLast: [read[0].onPlate, read[read.length - 1].onPlate],
    pageInkOnSkyLowest: lowest(read, "onSky"),
    pageInkOnSkyInTheFrameBeforeTheChange: changed > 0 ? read[changed - 1].onSky : null,
    pictures,
  };
  await pressButton();
  await wait(700);
}

if (cases.includes("fade")) {
  // The slow fade, with no hand on the dial: the static Sunrise, then midnight held, as the
  // switch in Settings changes the sky. The page hears of it the way it hears that its window
  // is shown again.
  await fresh();
  await value(READ);
  await value(`localStorage.setItem("sky.held", "0"); document.dispatchEvent(new Event("visibilitychange")); true`);
  await wait(3000);
  const read = await readings();
  const near = (ms) => read.find((frame) => frame.at >= ms) ?? read[read.length - 1];
  const changed = read.find((frame) => frame.wears === "night");
  results.fade = {
    framesRead: read.length,
    skyMiddleAtMs: Object.fromEntries([0, 500, 1000, 1500, 2500].map((ms) => [ms, near(ms).sky])),
    differentSkies: new Set(read.map((frame) => frame.sky)).size,
    foregroundChangedAtMs: changed?.at ?? null,
    pageInkOnSkyLowest: lowest(read, "onSky"),
  };

  // A start in the dark: the sky that is held is there at once, not faded down from Sunrise.
  const { identifier } = await send("Page.addScriptToEvaluateOnNewDocument", {
    source: `addEventListener("DOMContentLoaded", () => {
      window.__start = []; const began = performance.now();
      const read = () => {
        const stops = getComputedStyle(document.body).backgroundImage.match(/rgba?\\([^)]*\\)/g) ?? [];
        window.__start.push([stops[Math.floor(stops.length / 2)] ?? "", document.documentElement.dataset.sky ?? null]);
        if (performance.now() - began < 3000) requestAnimationFrame(read);
      };
      read();
    });`,
  });
  await fresh(0);
  await wait(2600);
  const started = await value(`window.__start`);
  await send("Page.removeScriptToEvaluateOnNewDocument", { identifier });
  results.startInTheDark = {
    framesRead: started.length,
    differentSkies: new Set(started.map((frame) => frame[0])).size,
    woreAtTheEnd: started[started.length - 1][1],
  };
  await fresh();
}

// The page's two inks on each of the sky's six colours, with the sky held at four hours of the
// even day: the contrast ratio of WCAG 2, from the light end of the gradient to the far end.
const INKS = `(() => {
  const root = getComputedStyle(document.documentElement);
  const body = getComputedStyle(document.body);
  const probe = document.createElement("i");
  document.body.append(probe);
  const rgb = (colour) => {
    probe.style.color = colour;
    return getComputedStyle(probe).color.match(/[\\d.]+/g).slice(0, 3).map(Number);
  };
  const light = (colour) => {
    const [r, g, b] = colour.map((part) => {
      const v = part / 255;
      return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (a, b) => {
    const [high, low] = [light(a), light(b)].sort((x, y) => y - x);
    return Math.round(((high + 0.05) / (low + 0.05)) * 10) / 10;
  };
  const sky = ["--sun-light", "--sun-pale", "--sun-ivory", "--sun-apricot", "--sun-peach", "--sun-blush"].map(
    (name) => rgb(body.getPropertyValue(name)),
  );
  // An ink that is not solid (the pale soft one) is laid over the colour it stands on first.
  const laid = (ink, ground) => {
    probe.style.color = ink;
    const parts = getComputedStyle(probe).color.match(/[\\d.]+/g).map(Number);
    const through = parts[3] ?? 1;
    return [0, 1, 2].map((i) => parts[i] * through + ground[i] * (1 - through));
  };
  const on = (ink) => sky.map((colour) => ratio(laid(root.getPropertyValue(ink), colour), colour));
  const read = { wears: document.documentElement.dataset.sky ?? null, ink: on("--fg"), softInk: on("--fg-soft") };
  probe.remove();
  return read;
})()`;

if (cases.includes("ink")) {
  results.ink = {};
  // The hours of the day, and the ones round the horizon, where the sky turns from its light
  // side to its dark one (lib/sky.ts): on the even day the sun is on it at six and at eighteen.
  for (const hour of [9, 12, 15, 17, 17.5, 17.75, 18, 18.02, 18.25, 18.5, 19, 5.98, 6]) {
    await fresh(hour * 60);
    await wait(400);
    results.ink[`at${hour}`] = await value(INKS);
  }
  await fresh();
}

// The read-out in the middle of the open panel: the clock, the kind of light, the switch between
// the sky and the cover, and the sun's way back. Every corner of what shows there has to stand
// clear of the hour marks, which end 80 of the face's 280 units from its middle, and the switch
// has to stand in the middle under the kind of light, in one place for both of its names. Read
// in three window sizes and five scales, behind the cover and with the sky showing and the sun
// moved by hand. The switch is only there on a page with a cover to light the window (the
// laboratory's `playing`); elsewhere it is reported as missing.
const READOUT = `(() => {
  const face = document.querySelector(".sundial__face").getBoundingClientRect();
  const unit = face.width / 280;
  const mid = { x: face.left + face.width / 2, y: face.top + face.height / 2 };
  const round = (v) => Math.round(v * 10) / 10;
  const parts = {};
  let far = 0;
  for (const name of ["clock", "phase", "toggle", "back"]) {
    const el = document.querySelector(".sundial__" + name);
    const style = getComputedStyle(el);
    if (style.visibility !== "visible" || Number(style.opacity) === 0) continue;
    const b = el.getBoundingClientRect();
    const corner = Math.max(
      ...[b.left, b.right].flatMap((x) => [b.top, b.bottom].map((y) => Math.hypot(x - mid.x, y - mid.y) / unit)),
    );
    far = Math.max(far, corner);
    parts[name] = {
      text: el.textContent.trim(),
      fromMiddle: [round((b.top - mid.y) / unit), round((b.bottom - mid.y) / unit)],
      width: round(b.width / unit),
      offCentre: round(Math.abs((b.left + b.right) / 2 - mid.x) / unit),
      farthestCorner: round(corner),
    };
  }
  return { parts, clearOfMarks: round(80 - far) };
})()`;

if (cases.includes("read")) {
  const coverBefore = await value(`localStorage.getItem("cover.light")`);
  const runs = [];
  for (const [width, height] of [[880, 600], [1100, 740], [1920, 1080]]) {
    for (const scale of [1, 1.25, 1.5, 1.75, 2]) {
      await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false });
      for (const cover of ["1", "0"]) {
        await value(`localStorage.setItem("cover.light", "${cover}")`);
        // With the sky showing the sun is held at three in the afternoon, off the sky the
        // window would show, so that the way back is there too.
        await fresh(cover === "1" ? null : 15 * 60);
        await openPanel();
        await wait(400);
        runs.push({ window: [width, height], scale, cover: cover === "1" ? "lights the window" : "off", ...(await value(READOUT)) });
      }
    }
  }
  const withSwitch = runs.filter((run) => run.parts.toggle !== undefined);
  const places = new Set(withSwitch.map((run) => run.parts.toggle.fromMiddle.join(" to ")));
  results.read = {
    runs: runs.length,
    switchThere: withSwitch.length,
    switchNames: [...new Set(withSwitch.map((run) => run.parts.toggle.text))],
    switchPlaces: [...places],
    switchOffCentreMost: Math.max(0, ...withSwitch.map((run) => run.parts.toggle.offCentre)),
    leastClearOfMarks: Math.min(...runs.map((run) => run.clearOfMarks)),
    leastClearRun: runs.reduce((least, run) => (run.clearOfMarks < least.clearOfMarks ? run : least)),
    behindTheCover: runs.find((run) => run.cover === "lights the window" && run.scale === 1 && run.window[0] === 1100),
    skyShowing: runs.find((run) => run.cover === "off" && run.scale === 1 && run.window[0] === 1100),
  };
  await value(
    coverBefore === null ? `localStorage.removeItem("cover.light")` : `localStorage.setItem("cover.light", ${JSON.stringify(coverBefore)})`,
  );
  await send("Emulation.clearDeviceMetricsOverride");
  await fresh();
}

// The panel in the least window the program allows (880 by 600, src-tauri/tauri.conf.json): the
// page is told it is that large, and the open panel has to lie inside it.
if (cases.includes("fit")) {
  await send("Emulation.setDeviceMetricsOverride", { width: 880, height: 600, deviceScaleFactor: 0, mobile: false });
  await fresh();
  await openPanel();
  await wait(300);
  results.fit = await value(`(() => {
    const plate = document.querySelector(".sundial__plate").getBoundingClientRect();
    const page = document.documentElement;
    return {
      window: [innerWidth, innerHeight],
      panelLeftTopRightBottom: [plate.left, plate.top, plate.right, plate.bottom].map(Math.round),
      inside: plate.left >= 0 && plate.top >= 0 && plate.right <= innerWidth && plate.bottom <= innerHeight,
      pageScrolls: page.scrollWidth > innerWidth || page.scrollHeight > innerHeight,
    };
  })()`);
  await still("fit");
  await send("Emulation.clearDeviceMetricsOverride");
  await fresh();
}

console.log(JSON.stringify(results, null, 2));
socket.close();
