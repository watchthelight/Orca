// <wtl> project: orca | file: scripts/ab/reference.mjs | author: watchthelight </wtl>
// Takes the pictures the WebView interface draws of the design laboratory's states, one
// program start for each state, as the side of an A/B comparison that does not change
// (docs/plans/native-interface-2.6.md).
//
//   node scripts/ab/reference.mjs --exe <orca.exe> --out <folder> [--sky 30] [--scale 1.5]
//        [--states home,settings,...] [--size 1100x740] [--port 9391]
//
// The program has to be a build that reads the development switches and has the laboratory
// inside: a debug build made with `tauri build --debug --no-bundle --config
// src-tauri/tauri.lab.conf.json`, or the same without `--debug` and with
// CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true. It runs with the simulated player, signed
// out, next to any other copy, with a data folder and a browser profile of its own under the
// out folder. No player is touched and nothing sounds.
//
// For each state it writes `<state>@<scale>.png`, the browser's own picture of the page
// through its debugging port, and `<state>.json`, every run of text with the place and the
// font the browser gave it. `--sky` fixes the sun's height in degrees, since the sky follows
// the clock otherwise. `--scale` has the browser draw as on a display of that scale.
//
// `--night <minutes>` is for the night sky, whose stars and Milky Way the laboratory's `sky=`
// does not draw (chrome/Stars.svelte is told the sky by the live sky, and `sky=` only paints the
// colours). It holds the dial at that time of day on the even day, as the dial's hand does
// (lib/livesky.ts `holdSky`: `sky.held` in the page's storage, then a reload), so the sun
// stands where the time puts it and `--sky` is not used. The stars turn with the clock, so the
// page is given a fixed one: the time zone is UTC and `new Date()` gives 2026-12-16 12:00 UTC,
// which makes the held time the instant 2026-12-16 00:00 UTC plus those minutes over 40 N,
// 0 E. `still --night <minutes>` draws the same instant. `--sky-maps <folder>` is where the
// finer maps (glow-8k.bin, glow-16k.bin) are: they are copied to the profile and handed to the
// program as `ORCA_DEV_SKY_DIR`, so nothing is fetched. A second picture is taken a few seconds
// after the first and compared, to show that the sky stands still.
import { spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

export const STATES = [
  "home", "home-tidal", "home-closed", "home-menu", "home-failed", "intro", "name", "join",
  "settings", "friends", "hosting", "asking", "connecting", "waiting", "pod-empty", "playing",
  "playing-guest", "paused", "away", "away-guest", "add", "sync", "sync-guest", "over-left",
  "over-ended", "over-unreachable", "playing&compact=1", "playing&panel=chat", "crash", "logs",
  "type", "support",
];

// Views the laboratory has no state of its own for: a laboratory state, then what a person
// would press to get there, one press at a time with the transition given time to end. The
// picture's name is the key. `--states extra` takes them all.
const press = (selector, index = 0) =>
  `document.querySelectorAll(${JSON.stringify(selector)})[${index}]?.click()`;
const next = `[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "Next")?.click()`;
export const EXTRA = {
  ...Object.fromEntries([1, 2, 3, 4, 5, 6].map((i) => [`settings-${i}`, { lab: "settings", steps: [press('[role="tab"]', i)] }])),
  dial: { lab: "home", steps: [press('button[aria-label="Sky"]')] },
  "dial-playing": { lab: "playing", steps: [press('button[aria-label="Sky"]')] },
  ...Object.fromEntries([1, 2, 3, 4].map((n) => [`intro-${n + 1}`, { lab: "intro", steps: Array(n).fill(next) }])),
};

// More views, one file a part of the program under scripts/ab/extra/ (each exports `EXTRA`), so
// work on different parts never edits the same table. An entry may also carry `stub`: the
// source of a function `(command, args) => answer` laid over the page's calls to the program
// before the page loads. Where it returns anything but undefined, that is the answer (as a
// resolved promise); otherwise the call goes through. A library, a heart or the marks of who
// has a track are then drawn from made-up answers, and no player is asked anything.
const extraDir = new URL("./extra/", import.meta.url);
if (existsSync(extraDir)) {
  for (const file of readdirSync(extraDir).filter((f) => f.endsWith(".mjs")).sort()) {
    Object.assign(EXTRA, (await import(new URL(file, extraDir))).EXTRA);
  }
}

/** The page-side script that lays `stub` over the program's calls (Tauri's `invoke`). */
function stubScript(stub) {
  return `(() => {
    const stub = (${stub});
    const wrap = (internals) => {
      if (!internals || internals.__orcaStubbed) return internals;
      const real = internals.invoke.bind(internals);
      internals.invoke = (command, args, options) => {
        const answer = stub(command, args ?? {});
        return answer === undefined ? real(command, args, options) : Promise.resolve(answer);
      };
      internals.__orcaStubbed = true;
      return internals;
    };
    // Tauri sets its bridge up in a script of its own that may run after this one, and may
    // replace it, so the stub is laid on whenever the bridge is there and not yet stubbed: at
    // once, on every turn for the first seconds, and again when the steps run.
    const lay = () => { if (window.__TAURI_INTERNALS__) wrap(window.__TAURI_INTERNALS__); };
    lay();
    const until = Date.now() + 5000;
    const again = () => { lay(); if (Date.now() < until) setTimeout(again, 4); };
    again();
    document.addEventListener("DOMContentLoaded", lay);
  })()`;
}

const options = { sky: "30", scale: "1", size: "1100x740", port: "9391", states: null, exe: null, out: null, night: null, "sky-maps": null };
const words = process.argv.slice(2);
while (words.length) options[words.shift().replace(/^--/, "")] = words.shift();
if (!options.exe || !options.out) {
  console.error("usage: reference.mjs --exe <orca.exe> --out <folder> [--sky deg] [--scale n] [--states a,b] [--size WxH] [--port n]");
  process.exit(2);
}
const out = path.resolve(options.out);
mkdirSync(path.join(out, "_profile"), { recursive: true });
const night = options.night !== null;
if (options["sky-maps"]) cpSync(path.resolve(options["sky-maps"]), path.join(out, "_profile", "sky"), { recursive: true });
const [width, height] = options.size.split("x").map(Number);
const states =
  options.states === "extra" ? Object.keys(EXTRA) : options.states ? options.states.split(",") : STATES;

async function page(port) {
  for (let tries = 0; tries < 80; tries++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const found = list.find((entry) => entry.type === "page" && entry.url.includes("lab="));
      if (found) return found;
    } catch {
      // Not listening yet.
    }
    await sleep(250);
  }
  throw new Error("the page did not come up");
}

for (const state of states) {
  const extra = EXTRA[state];
  // Every state starts from a clean page storage. The profile is shared by the states of a run
  // (and by runs), and a view that turns the live sky on (intro-sky-on keeps sky.live and a
  // place) left a live sky behind in every view taken after it.
  rmSync(path.join(out, "_profile", "browser", "EBWebView", "Default", "Local Storage"), {
    recursive: true,
    force: true,
  });
  const lab = extra ? extra.lab : state;
  const name = state.replace(/[^a-z0-9=-]+/g, "_");
  const child = spawn(path.resolve(options.exe), [], {
    stdio: "ignore",
    env: {
      ...process.env,
      ORCA_DEV_MANY: "1",
      ORCA_DEV_ACCOUNTS: "off",
      ORCA_DEV_PLAYER: "sim",
      ORCA_DEV_LAB: night || extra?.clock ? lab : `${lab}&sky=${options.sky}`,
      ...(options["sky-maps"] ? { ORCA_DEV_SKY_DIR: path.join(out, "_profile", "sky") } : {}),
      ORCA_DEV_SIZE: options.size,
      ORCA_DEV_DEBUG_PORT: options.port,
      ORCA_DEV_DATA_DIR: path.join(out, "_profile", "data"),
      ORCA_DEV_FRIENDS_DIR: path.join(out, "_profile", "data"),
      WEBVIEW2_USER_DATA_FOLDER: path.join(out, "_profile", "browser"),
    },
  });
  try {
    const target = await page(options.port);
    const socket = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((done) => socket.addEventListener("open", done));
    let next = 0;
    const waiting = new Map();
    // The stub answers the page's calls to the program where they travel: Tauri 2 sends each
    // as a request to ipc.localhost/<command>, which the debugging connection can hold and
    // answer itself. Laying it over the page's own `invoke` did not take, as Tauri keeps that
    // object fixed. `{ reject: "text" }` from the stub answers with an error, `{ hold: true }`
    // never answers.
    const stubFn = extra?.stub ? (0, eval)(`(${extra.stub})`) : null;
    const answerCall = (params) => {
      const url = new URL(params.request.url);
      const command = decodeURIComponent(url.pathname.replace(/^\//, ""));
      if (params.request.method === "OPTIONS") return send("Fetch.continueRequest", { requestId: params.requestId });
      let args = {};
      try {
        args = JSON.parse(params.request.postData ?? "{}");
      } catch {
        // A body that is not JSON (bytes): the stub sees no arguments.
      }
      let answer;
      try {
        answer = stubFn(command, args);
      } catch {
        answer = undefined;
      }
      if (answer === undefined) return send("Fetch.continueRequest", { requestId: params.requestId });
      // `{ hold: true }`: the call is never answered, so the page stays as it is while one is
      // on its way (a start that has not come back yet).
      if (answer !== null && typeof answer === "object" && answer.hold === true && Object.keys(answer).length === 1) return null;
      const failed = answer !== null && typeof answer === "object" && "reject" in answer && Object.keys(answer).length === 1;
      const origin = params.request.headers?.Origin ?? params.request.headers?.origin ?? "*";
      return send("Fetch.fulfillRequest", {
        requestId: params.requestId,
        responseCode: 200,
        responseHeaders: [
          { name: "Content-Type", value: "application/json" },
          { name: "Tauri-Response", value: failed ? "error" : "ok" },
          { name: "Access-Control-Allow-Origin", value: origin },
          { name: "Access-Control-Expose-Headers", value: "Tauri-Response" },
        ],
        body: Buffer.from(JSON.stringify(failed ? answer.reject : answer)).toString("base64"),
      });
    };
    socket.addEventListener("message", (event) => {
      const message = JSON.parse(event.data);
      if (message.method === "Fetch.requestPaused" && stubFn) {
        answerCall(message.params);
        return;
      }
      if (waiting.has(message.id)) {
        waiting.get(message.id)(message.result);
        waiting.delete(message.id);
      }
    });
    const send = (method, params = {}) =>
      new Promise((done) => {
        const id = ++next;
        waiting.set(id, done);
        socket.send(JSON.stringify({ id, method, params }));
      });
    // 2.5.6 picks the colour of this side's picture at random on a first start and keeps it as
    // `orca.hue`; the lab's own fixed hue is 30. It is set before the page is read for good, so
    // every picture shows the same colour as the Rust side draws.
    const hue = await send("Runtime.evaluate", { returnByValue: true, expression: `localStorage.getItem("orca.hue")` });
    if (hue?.result?.value !== "30") {
      await send("Runtime.evaluate", { expression: `localStorage.setItem("orca.hue", "30")` });
      await send("Page.reload", {});
      await sleep(1500);
    }
    if (night || extra?.clock) {
      // The clock the sky reads, fixed; the page is then given the held time and loaded again.
      // An entry of EXTRA may name its own instant (`clock`, an ISO time in UTC) without
      // holding the sun: the live sky is then computed for that instant and the place the
      // entry's stub gives (the intro's Use my location).
      const instant = extra?.clock ? Date.parse(extra.clock) : Date.UTC(2026, 11, 16, 12, 0, 0);
      // The zone the clock is read in (`tz`, an IANA name): the page works out the time of day
      // by the local clock (lib/dial.ts minutesNow), as a listener in that zone has it.
      await send("Emulation.setTimezoneOverride", { timezoneId: extra?.tz ?? "UTC" });
      await send("Page.addScriptToEvaluateOnNewDocument", {
        source: `(() => { const Real = Date; const fixed = ${instant};
          class Fixed extends Real { constructor(...a) { if (a.length === 0) super(fixed); else super(...a); } static now() { return fixed; } }
          window.Date = Fixed; })()`,
      });
      if (night) {
        await send("Runtime.evaluate", { expression: `localStorage.setItem("sky.held", ${JSON.stringify(String(options.night))})` });
      }
      await send("Page.reload", {});
      await sleep(1500);
    }
    if (extra?.stub) {
      await send("Fetch.enable", { patterns: [{ urlPattern: "*ipc.localhost/*", requestStage: "Request" }] });
      await send("Page.addScriptToEvaluateOnNewDocument", { source: stubScript(extra.stub) });
      await send("Page.reload", {});
      await sleep(1500);
    }
    if (Number(options.scale) !== 1) {
      await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: Number(options.scale), mobile: false });
    }
    await send("Runtime.evaluate", { awaitPromise: true, expression: "document.fonts.ready.then(() => true)" });
    // The pointer of whoever sits at the computer may be over the window, and a control under
    // it is drawn as pointed at. The page is told the pointer is in a corner where no control
    // is, so every picture is of the screen at rest.
    await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 2, y: height - 2 });
    // A window without the focus steps its title bar back (chrome/TitleBar.svelte), and a test
    // copy started beside other windows may not get it: the page is told it has it.
    await send("Emulation.setFocusEmulationEnabled", { enabled: true });
    await send("Runtime.evaluate", { expression: "window.dispatchEvent(new Event('focus'))" });
    // Long enough for a screen's entrance and the loading window's leave to have ended.
    await sleep(night ? 8000 : 3500);
    if (extra?.stub) await send("Runtime.evaluate", { expression: stubScript(extra.stub) });
    // The scripts added for new documents do not run in this program's page, so the clock of an
    // entry is laid over `Date` here, once the page stands: what reads the time afterwards (the
    // live sky, when a place is given) reads the entry's instant.
    if (extra?.clock) {
      await send("Runtime.evaluate", {
        expression: `(() => { const Real = Date; const fixed = ${Date.parse(extra.clock)};
          class Fixed extends Real { constructor(...a) { if (a.length === 0) super(fixed); else super(...a); } static now() { return fixed; } }
          window.Date = Fixed; })()`,
      });
    }
    for (const step of extra?.steps ?? []) {
      await send("Runtime.evaluate", { expression: step });
      await sleep(1500);
    }
    // The presses moved the pointer nowhere, but a pressed control keeps the focus: the
    // picture is of the view at rest, as a person who used the mouse would see it.
    await send("Runtime.evaluate", { expression: "document.activeElement?.blur()" });
    const runs = (
      await send("Runtime.evaluate", {
        returnByValue: true,
        expression: `(() => {
          const runs = [];
          const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
          for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            const text = node.textContent.trim();
            if (!text) continue;
            const range = document.createRange();
            range.selectNodeContents(node);
            const box = range.getBoundingClientRect();
            if (box.width === 0) continue;
            const style = getComputedStyle(node.parentElement);
            runs.push({ text, x: box.x, y: box.y, w: box.width, h: box.height, family: style.fontFamily.split(",")[0].replaceAll('"', ""), size: style.fontSize, weight: style.fontWeight, line: style.lineHeight, spacing: style.letterSpacing, color: style.color, transform: style.textTransform });
          }
          return { scale: devicePixelRatio, inner: [innerWidth, innerHeight], runs };
        })()`,
      })
    ).result.value;
    const shot = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(path.join(out, `${name}@${options.scale}.png`), Buffer.from(shot.data, "base64"));
    if (night) {
      // A second picture a few seconds on: the same if nothing in the sky moves or twinkles.
      await sleep(4000);
      const again = await send("Page.captureScreenshot", { format: "png" });
      console.log(`${state}: second picture ${again.data === shot.data ? "is identical to" : "differs from"} the first`);
      writeFileSync(path.join(out, `${name}@${options.scale}-later.png`), Buffer.from(again.data, "base64"));
    }
    writeFileSync(path.join(out, `${name}.json`), JSON.stringify(runs, null, 1));
    console.log(`${state}: ${runs.runs.length} runs of text, ${runs.inner.join(" by ")} at ${runs.scale}`);
    socket.close();
  } catch (error) {
    console.log(`${state}: failed, ${error.message ?? error}`);
  }
  spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
  await sleep(700);
}
process.exit(0);
