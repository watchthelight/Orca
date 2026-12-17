// <wtl> project: orca | file: scripts/motion/pace.mjs | author: watchthelight </wtl>
// Frame pacing of the motion scenes in the real program, on a real display: starts the
// laboratory build of Orca (pnpm -C apps/desktop tauri build --debug --no-bundle --config
// src-tauri/tauri.lab.conf.json) at a place on a chosen display, drives it through its
// debugging port with synthetic input (the person's own pointer does not move), and counts the
// spacing of the frames the page draws while each scene runs.
//
// Usage: node scripts/motion/pace.mjs <label> <x,y in the display's units> [port]
// Prints one JSON line per scene. The window is on screen for about fifteen seconds.
import { spawn } from "node:child_process";

const [label = "run", at = "40,40", portText = "9333"] = process.argv.slice(2);
const port = Number(portText);
const exe = new URL("../../target/debug/orca.exe", import.meta.url);

function launch(state) {
  return spawn(exe.pathname.replace(/^\/([A-Za-z]:)/, "$1"), [], {
    env: {
      ...process.env,
      CC: "",
      ORCA_DEV_LAB: state,
      ORCA_DEV_SIZE: "1100x740",
      ORCA_DEV_AT: at,
      ORCA_DEV_MANY: "1",
      ORCA_DEV_ACCOUNTS: "off",
      ORCA_DEV_DEBUG_PORT: String(port),
      // Its own browser: a copy that shares the installed Orca's would join that browser, and
      // the debugging port it asks for would be ignored.
      WEBVIEW2_USER_DATA_FOLDER: new URL(`../../target/motion/webview-${port}`, import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1"),
    },
    stdio: "ignore",
  });
}

async function page() {
  for (let i = 0; i < 100; i += 1) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const found = list.find((t) => t.type === "page" && t.url.includes("lab="));
      if (found !== undefined) return found.webSocketDebuggerUrl;
    } catch {
      // Not up yet.
    }
    await new Promise((r) => setTimeout(r, 200));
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
  return new Promise((resolve) => socket.addEventListener("open", () => resolve({ send, socket })));
}

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

async function value(send, expression) {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  return result.result.value;
}

async function scene(name, state, act) {
  if (process.env.PACE_ONLY !== undefined && process.env.PACE_ONLY !== name) return;
  const child = launch(state);
  try {
    const { send, socket } = await connect(await page());
    await wait(1500);
    const facts = await value(send, "({ dpr: devicePixelRatio, w: innerWidth, h: innerHeight })");
    await value(
      send,
      `(() => { window.__frames = []; const tick = (t) => { window.__frames.push(t); requestAnimationFrame(tick); }; requestAnimationFrame(tick); })()`,
    );
    // An experiment: a style laid over the page for this run only (PACE_CSS).
    if (process.env.PACE_CSS !== undefined) {
      await value(send, `document.head.insertAdjacentHTML("beforeend", ${JSON.stringify(`<style>${process.env.PACE_CSS}</style>`)})`);
    }
    await wait(300);
    // The scene's bounds on the machine's own clock as well (process.hrtime reads
    // QueryPerformanceCounter on Windows), so a record taken outside the page, such as
    // PresentMon's, can be cut to the same stretch.
    const hrStart = process.hrtime.bigint();
    const start = await value(send, "performance.now()");
    await act(send);
    await wait(900);
    const end = await value(send, "performance.now()");
    const hrEnd = process.hrtime.bigint();
    const frames = await value(send, `window.__frames.filter((t) => t >= ${start} && t <= ${end})`);
    socket.close();
    const timed = frames.slice(1).map((t, i) => ({ gap: t - frames[i], at: Math.round(frames[i] - start) }));
    const long = timed.filter((g) => g.gap > 25).map((g) => `+${g.at}ms:${Math.round(g.gap)}`);
    const gaps = timed.map((g) => g.gap).sort((a, b) => a - b);
    const q = (p) => Math.round(gaps[Math.floor(p * (gaps.length - 1))] * 10) / 10;
    const frame = q(0.5);
    console.log(
      JSON.stringify({
        label,
        scene: name,
        dpr: facts.dpr,
        frames: frames.length,
        medianMs: frame,
        p95Ms: q(0.95),
        worstMs: Math.round(gaps[gaps.length - 1] * 10) / 10,
        // A frame that took more than one and a half refreshes is a frame the screen repeated.
        dropped: gaps.filter((g) => g > frame * 1.5).length,
        long,
        hrStartNs: String(hrStart),
        hrEndNs: String(hrEnd),
      }),
    );
  } finally {
    child.kill();
    await wait(600);
  }
}

async function center(send, selector, index) {
  return value(
    send,
    `(() => { const e = document.querySelectorAll(${JSON.stringify(selector)})[${index}]; const b = e.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`,
  );
}

const mouse = (send, type, x, y) =>
  send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1, pointerType: "mouse" });

await scene("drag", "playing&queue=8&art=warm", async (send) => {
  const from = await center(send, "[data-upcoming] .row__grip", 5);
  const to = await center(send, "[data-upcoming] .row__grip", 1);
  await mouse(send, "mousePressed", from.x, from.y);
  for (let i = 1; i <= 60; i += 1) {
    await mouse(send, "mouseMoved", from.x, from.y + ((to.y - from.y) * i) / 60);
    await wait(16);
  }
  await mouse(send, "mouseReleased", to.x, to.y);
});

await scene("next-track", "playing&queue=8&art=warm", async (send) => {
  for (let i = 0; i < 2; i += 1) {
    await value(send, `document.querySelector('button[aria-label*="Next" i]')?.click()`);
    await wait(150);
  }
});

await scene("screen", "home", async (send) => {
  await value(send, `[...document.querySelectorAll("button")].find((b) => /settings/i.test(b.textContent + (b.ariaLabel ?? "")))?.click()`);
  await wait(500);
  await value(send, `document.querySelector('button[aria-label*="Back" i]')?.click()`);
});
