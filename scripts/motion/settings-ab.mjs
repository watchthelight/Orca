// <wtl> project: orca | file: scripts/motion/settings-ab.mjs | author: watchthelight </wtl>
// The four Settings A/B pairs (docs/design/settings-ab.md), pictured and measured in the
// WebView2 of the test machine through the debugging port of the laboratory build that
// scripts/vm/vm-session.ps1 opened there:
//
//   node scripts/motion/settings-ab.mjs <address:port> <folder> [stills|measure|clips|all|quick|integrated]
//
// The variants (`ab=` in the laboratory address, lib/preview.ts) existed until the picks of
// 2026-12-14 were folded in; that build is gone and the address word is now ignored.
// `integrated` takes one set of stills (1100x740 and 880x600 at 150 percent) of the Settings
// as they are now, with the same data and frame as before.
//
// Every picture of one pair has the same data (lab/Lab.svelte: twelve friends, one request),
// the same starting state and the same frame. Sizes are set with the browser's device metrics
// (Emulation.setDeviceMetricsOverride) at 1 and 1.5 device pixels per CSS pixel; that is
// emulated scaling inside one real window, and the report says so. Clips are the browser's own
// screencast at normal speed, written as numbered pictures with their times (clip.txt) for
// ffmpeg. Prints one JSON object with the measurements. Friends, names and Pods are made up:
// every result is Passed simulation at best. Nothing opens or moves on the computer this
// script runs on.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [at, out, what = "all"] = process.argv.slice(2);
if (at === undefined || out === undefined) {
  console.error("usage: node scripts/motion/settings-ab.mjs <address:port> <folder> [stills|measure|clips|all]");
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

// `quick` takes the stills at 1100x740 and 100 percent only, for a first look.
const QUICK = what === "quick" || what === "integrated";
const SIZES = QUICK
  ? [[1100, 740]]
  : [
      [880, 600],
      [1100, 740],
      [1600, 900],
    ];
const SCALES = what === "integrated" ? [1, 1.5] : QUICK ? [1] : [1, 1.5];
const VARIANTS = what === "integrated" ? ["current"] : ["current", "a", "b"];
const SKY = process.env.SETTINGS_AB_SKY ?? "40";

async function size(width, height, scale) {
  await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false });
}
async function reduced(on) {
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: on ? "reduce" : "no-preference" }] });
}

/** Opens Settings in the laboratory with every pair at `variant` for pair `pair`, others current. */
async function open(pair, variant, extra = "") {
  const ab = variant === "current" ? "" : `&ab=${pair}${variant}`;
  // A clean page store each time, so a saved choice of one run does not leak into the next.
  // The sky is held at one sun height (lab `sky=<deg>`), so the clock does not change the frame.
  const sky = extra.includes("sky=") ? "" : `&sky=${SKY}`;
  await send("Page.navigate", { url: `${origin}/index.html?lab=settings${ab}${extra}${sky}` });
  for (let i = 0; i < 100; i += 1) {
    await wait(100);
    if (await value(`document.querySelector(".settings__pane") !== null`).catch(() => false)) break;
  }
  await wait(600);
}
// The avatar's colour is drawn at random once (lib/profile.ts); every run keeps the same one.
const clean = () => value(`(localStorage.clear(), sessionStorage.clear(), localStorage.setItem("orca.hue", "150"), true)`);

async function still(name) {
  const shot = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(out, `${name}.png`), Buffer.from(shot.data, "base64"));
}

const centerOf = (find) =>
  value(`(() => { const e = ${find}; if (!e) return null; e.scrollIntoView({ block: "nearest" }); const b = e.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`);
async function press(find) {
  const point = await centerOf(find);
  if (point === null) throw new Error(`nothing to press: ${find}`);
  const mouse = (type, buttons) => send("Input.dispatchMouseEvent", { type, x: point.x, y: point.y, button: "left", buttons, clickCount: 1, pointerType: "mouse" });
  await mouse("mouseMoved", 0);
  await mouse("mousePressed", 1);
  await mouse("mouseReleased", 0);
}
/** A press where it is now, without scrolling it into view first. */
async function pressHere(find) {
  const point = await value(`(() => { const e = ${find}; const b = e.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`);
  const mouse = (type, buttons) => send("Input.dispatchMouseEvent", { type, x: point.x, y: point.y, button: "left", buttons, clickCount: 1, pointerType: "mouse" });
  await mouse("mouseMoved", 0);
  await mouse("mousePressed", 1);
  await mouse("mouseReleased", 0);
}
async function key(name, code, keyCode) {
  await send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: name, code, windowsVirtualKeyCode: keyCode });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key: name, code, windowsVirtualKeyCode: keyCode });
}
const tab = (pane) => `document.querySelectorAll(".settings__tab")[${["profile", "player", "sky", "friends", "privacy", "updates", "help"].indexOf(pane)}]`;
const button = (word) => `[...document.querySelectorAll(".settings__pane button")].find((one) => one.textContent.trim() === ${JSON.stringify(word)} && one.offsetParent !== null)`;

/** How far the pane would have to scroll to show `find` whole: 0 when it is in view. */
const scrollNeeded = (find) =>
  value(`(() => {
    const e = ${find}; if (!e) return null;
    const pane = document.querySelector(".settings__pane").getBoundingClientRect();
    const b = e.getBoundingClientRect();
    return Math.max(0, Math.round(b.bottom - pane.bottom));
  })()`);

// ---------------------------------------------------------------- stills
async function stills() {
  const cases = [
    // Pair 1: the Friends tab, list as it loads; and with nobody yet; and when the list fails.
    { pair: 1, name: "friends", extra: "&pane=friends" },
    { pair: 1, name: "friends-empty", extra: "&pane=friends&friends=empty", sizes: [[880, 600]] },
    { pair: 1, name: "friends-fail", extra: "&pane=friends&friends=down", sizes: [[880, 600]] },
    // Pair 2: Profile in a Pod after a name the Pod refused; and Privacy, the longest help.
    { pair: 2, name: "name-refused", extra: "&pane=profile&role=guest&namefail=1", act: saveName },
    { pair: 2, name: "privacy", extra: "&pane=privacy" },
    { pair: 2, name: "friend-settings", extra: "&pane=friends", act: () => press(button("Friend settings")) },
    // Pair 3: Sky with Follow the sun on and a place filled in; and Profile.
    { pair: 3, name: "sky", extra: "&pane=sky", act: skyFilled },
    { pair: 3, name: "profile", extra: "&pane=profile" },
    { pair: 3, name: "updates", extra: "&pane=updates" },
  ];
  for (const one of cases) {
    for (const variant of VARIANTS) {
      for (const [width, height] of QUICK ? SIZES : (one.sizes ?? SIZES)) {
        for (const scale of SCALES) {
          await size(width, height, scale);
          await open(one.pair, variant, one.extra);
          if (one.act) await one.act();
          await wait(500);
          await still(`p${one.pair}-${one.name}-${variant}-${width}x${height}@${scale * 100}`);
          await clean();
        }
      }
    }
  }
}

async function saveName() {
  await value(`(() => {
    const field = document.querySelector(".settings__namerow input");
    field.focus();
    field.value = "Trestle at the window";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  })()`);
  await press(`document.querySelector(".settings__namerow button[type=submit], .settings__namerow button")`);
  await wait(400);
}

async function skyFilled() {
  await value(`(() => {
    const box = [...document.querySelectorAll(".settings__pane input[type=checkbox]")][0];
    if (!box.checked) box.click();
    return true;
  })()`);
  await wait(300);
  await value(`(() => {
    const fields = [...document.querySelectorAll(".settings__place input")];
    const set = (field, text) => { field.value = text; field.dispatchEvent(new Event("input", { bubbles: true })); field.dispatchEvent(new Event("change", { bubbles: true })); };
    set(fields[0], "35.08");
    set(fields[1], "-106.65");
    return fields.length;
  })()`);
  await wait(300);
}

// ---------------------------------------------------------------- measurements
async function measure() {
  const result = {};
  await reduced(false);

  // Pair 1 at 880x600, 100 percent.
  result.friends = {};
  for (const variant of VARIANTS) {
    await size(880, 600, 1);
    await open(1, variant, "&pane=friends");
    const m = {};
    m.paneHeight = await value(`document.querySelector(".settings__pane").clientHeight`);
    m.requestScroll = await scrollNeeded(`[...document.querySelectorAll(".friends__person")].find((row) => row.textContent.includes("Accept"))`);
    m.firstFriendScroll = await scrollNeeded(`document.querySelector("#friends-all ~ .friends__list .friends__person, .friends__list .friends__open")?.closest(".friends__person")`);
    m.acceptScroll = await scrollNeeded(`[...document.querySelectorAll(".friends button")].find((one) => one.textContent.trim() === "Accept")`);
    m.joinScroll = await scrollNeeded(`[...document.querySelectorAll(".friends button")].find((one) => one.getAttribute("aria-label")?.startsWith("Ask to join") || one.getAttribute("aria-label")?.endsWith(": Kai"))`);
    m.makeCodeScroll = await scrollNeeded(`[...document.querySelectorAll(".friends button")].find((one) => /code/i.test(one.textContent))`);
    m.addFieldScroll = await scrollNeeded(`document.querySelector(".friends__field")`);
    // Copying a code: Make a code, then Copy, which appears beside the code.
    await press(`[...document.querySelectorAll(".friends button")].find((one) => /code/i.test(one.textContent))`);
    await wait(400);
    m.copyScrollAfterMake = await scrollNeeded(`document.querySelector(".friends__copy")`);
    m.clicks = { accept: 1, copyCode: 2, joinKai: 1 };

    // Open the last friend, then Back: where the list stands and where focus is.
    await open(1, variant, "&pane=friends");
    await value(`(() => { const rows = document.querySelectorAll(".friends__open"); rows[rows.length - 1].scrollIntoView({ block: "center" }); return true; })()`);
    await wait(200);
    m.beforeOpenTop = await value(`document.querySelector(".settings__pane").scrollTop`);
    await pressHere(`[...document.querySelectorAll(".friends__open")].at(-1)`);
    await wait(600);
    m.friendPageTop = await value(`document.querySelector(".settings__pane").scrollTop`);
    await press(`document.querySelector(".page__head button")`);
    await wait(600);
    m.afterBackTop = await value(`document.querySelector(".settings__pane").scrollTop`);
    m.focusAfterBack = await value(`(() => { const e = document.activeElement; return e?.getAttribute("aria-label") ?? e?.tagName ?? null; })()`);

    // Nobody yet: is there a way to add someone in view?
    await open(1, variant, "&pane=friends&friends=empty");
    m.emptyAddFieldScroll = await scrollNeeded(`document.querySelector(".friends__field")`);
    m.emptyAddFieldTop = await value(`(() => { const e = document.querySelector(".friends__field"); const p = document.querySelector(".settings__pane").getBoundingClientRect(); return e ? Math.round(e.getBoundingClientRect().top - p.top) : null; })()`);

    // The list fails: is Try again in the pane?
    await open(1, variant, "&pane=friends&friends=down");
    m.failRetry = await value(`[...document.querySelectorAll(".settings__pane button")].some((one) => one.textContent.trim() === "Try again" && one.offsetParent !== null)`);
    m.failText = await value(`[...document.querySelectorAll(".settings__pane [role=alert], .settings__pane [role=status]")].map((one) => one.textContent.trim()).filter(Boolean)`);
    result.friends[variant] = m;
    await clean();
  }

  // Pair 2: what a name save says, and whether anything moves.
  result.words = {};
  for (const variant of VARIANTS) {
    await size(1100, 740, 1);
    const m = {};
    for (const [label, extra] of [
      ["alone", "&pane=profile"],
      ["inPod", "&pane=profile&role=guest"],
      ["refused", "&pane=profile&role=guest&namefail=1"],
    ]) {
      await open(2, variant, extra);
      const before = await value(`[...document.querySelectorAll(".settings__pane h3, .settings__pane button")].slice(0, 12).map((e) => Math.round(e.getBoundingClientRect().top))`);
      await saveName();
      await wait(300);
      const after = await value(`[...document.querySelectorAll(".settings__pane h3, .settings__pane button")].slice(0, 12).map((e) => Math.round(e.getBoundingClientRect().top))`);
      m[label] = {
        said: await value(`[...document.querySelectorAll(".settings__pane [role=status], .settings__pane .confirm")].map((one) => one.textContent.trim()).filter(Boolean)`),
        moved: before.map((y, i) => (after[i] ?? y) - y).filter((d) => d !== 0),
        keptName: await value(`document.querySelector(".settings__namerow input").value`),
      };
      await clean();
    }
    // Words of help per category: the lines under controls, counted.
    m.helpWords = {};
    for (const pane of ["profile", "player", "sky", "friends", "privacy", "updates", "help"]) {
      await open(2, variant, `&pane=${pane}`);
      m.helpWords[pane] = await value(`[...document.querySelectorAll(".settings__pane .settings__line, .settings__pane .settings__notice, .settings__pane .friends__line")].map((one) => one.textContent.trim()).join(" ").split(/\\s+/).filter(Boolean).length`);
    }
    await open(2, variant, "&pane=friends");
    await press(button("Friend settings"));
    await wait(500);
    m.helpWords.friendSettings = await value(`[...document.querySelectorAll(".settings__pane .settings__line, .settings__pane .settings__notice")].map((one) => one.textContent.trim()).join(" ").split(/\\s+/).filter(Boolean).length`);
    result.words[variant] = m;
    await clean();
  }

  // Pair 3: page heights, the actions in view, where things start.
  result.proportions = {};
  for (const variant of VARIANTS) {
    const m = {};
    for (const [width, height] of SIZES) {
      await size(width, height, 1);
      const row = {};
      for (const pane of ["profile", "player", "sky", "friends", "privacy", "updates", "help"]) {
        await open(3, variant, `&pane=${pane}`);
        if (pane === "sky") await skyFilled();
        row[pane] = await value(`(() => {
          const pane = document.querySelector(".settings__pane");
          const box = pane.getBoundingClientRect();
          const buttons = [...pane.querySelectorAll("button, input")].filter((e) => e.offsetParent !== null);
          const inView = buttons.filter((e) => e.getBoundingClientRect().bottom <= box.bottom).length;
          return { scrollHeight: pane.scrollHeight, clientHeight: pane.clientHeight, controls: buttons.length, controlsInView: inView };
        })()`);
      }
      m[`${width}x${height}`] = row;
    }
    await size(1100, 740, 1);
    await open(3, variant, "&pane=sky");
    await skyFilled();
    m.sky = await value(`(() => {
      const names = [...document.querySelectorAll(".settings__fieldname")].map((e) => e.textContent.trim());
      const groups = [...document.querySelectorAll(".settings__pane .settings__group")].map((g) => Math.round(g.getBoundingClientRect().top));
      const locate = [...document.querySelectorAll(".settings__pane button")].find((b) => /location/i.test(b.textContent));
      return { fieldNames: names, groupTops: groups, locateTop: locate ? Math.round(locate.getBoundingClientRect().top) : null };
    })()`);
    m.alignment = await value(`(() => {
      const side = document.querySelector(".settings__side h1, .settings__top h1, .settings__top")?.getBoundingClientRect();
      const head = document.querySelector(".settings__heading").getBoundingClientRect();
      const list = document.querySelector(".settings__list").getBoundingClientRect();
      return { sideTitleTop: side ? Math.round(side.top) : null, paneHeadingTop: Math.round(head.top), paneHeadingLeft: Math.round(head.left), listTop: Math.round(list.top) };
    })()`);
    result.proportions[variant] = m;
    await clean();
  }

  // Pair 4: a reversal by keys and by mouse, read on every frame.
  result.motion = {};
  for (const variant of VARIANTS) {
    const m = {};
    for (const motionReduced of [false, true]) {
      await reduced(motionReduced);
      await size(1100, 740, 1);
      for (const by of ["keys", "mouse"]) {
        await open(4, variant, "&pane=profile");
        await value(`(${WATCH})()`);
        if (by === "keys") {
          await value(`(${tab("profile")}).focus(), true`);
          await key("ArrowDown", "ArrowDown", 40);
          await key("ArrowDown", "ArrowDown", 40);
          await wait(80);
          await key("ArrowUp", "ArrowUp", 38);
        } else {
          await press(tab("friends"));
          await wait(80);
          await press(tab("player"));
        }
        await wait(700);
        m[`${by}${motionReduced ? "Reduced" : ""}`] = await value(`window.__done()`);
      }
    }
    await reduced(false);
    result.motion[variant] = m;
    await clean();
  }
  return result;
}

/** Records every frame for 700 ms: layers of page, their opacity and blur, the ground's place. */
const WATCH = `() => {
  const frames = [];
  const began = performance.now();
  let last = began;
  let selectedAt = null;
  const tabs = [...document.querySelectorAll(".settings__tab")];
  const watcher = new MutationObserver(() => { if (selectedAt === null) selectedAt = performance.now() - began; });
  tabs.forEach((t) => watcher.observe(t, { attributes: true, attributeFilter: ["aria-selected"] }));
  const read = (now) => {
    const pages = [...document.querySelectorAll(".settings__page")];
    const shown = pages.filter((p) => Number.parseFloat(getComputedStyle(p).opacity) > 0.02);
    const holder = document.querySelector(".settings__pages");
    const glide = document.querySelector(".settings__glide");
    const y = new DOMMatrix(getComputedStyle(glide).transform === "none" ? undefined : getComputedStyle(glide).transform).f || Number.parseFloat((getComputedStyle(glide).translate || "0 0").split(" ")[1] || "0");
    frames.push({ t: Math.round(now - began), gap: Math.round(now - last), layers: shown.length, holderOpacity: Number.parseFloat(getComputedStyle(holder).opacity), glideY: Math.round(y * 10) / 10 });
    last = now;
    if (now - began < 700) requestAnimationFrame(read);
  };
  requestAnimationFrame(read);
  window.__done = () => {
    watcher.disconnect();
    const gaps = frames.slice(1).map((f) => f.gap);
    const steps = frames.slice(1).map((f, i) => Math.abs(f.glideY - frames[i].glideY));
    const focused = document.activeElement;
    return {
      frames: frames.length,
      longFrames: gaps.filter((g) => g > 25).length,
      worstFrame: Math.max(0, ...gaps),
      mostLayers: Math.max(0, ...frames.map((f) => f.layers)),
      framesWithTwoLayers: frames.filter((f) => f.layers > 1).length,
      biggestGlideStep: Math.round(Math.max(0, ...steps) * 10) / 10,
      glideEnd: frames.at(-1)?.glideY ?? null,
      firstSelectedChangeMs: selectedAt === null ? null : Math.round(selectedAt),
      focusOnSelectedTab: focused?.getAttribute("role") === "tab" && focused.getAttribute("aria-selected") === "true",
      selected: document.querySelector(".settings__tab[aria-selected=true]")?.textContent.trim(),
      path: frames.map((f) => [f.t, f.glideY, f.layers, Math.round(f.holderOpacity * 100) / 100]),
    };
  };
  return true;
}`;

// ---------------------------------------------------------------- clips
async function record(name, act, ms) {
  const folder = join(out, "clips", name);
  mkdirSync(folder, { recursive: true });
  const frames = [];
  listeners.set("Page.screencastFrame", (params) => {
    frames.push({ data: params.data, at: params.metadata.timestamp });
    void send("Page.screencastFrameAck", { sessionId: params.sessionId });
  });
  await send("Page.startScreencast", { format: "jpeg", quality: 85, everyNthFrame: 1 });
  await wait(300);
  await act();
  await wait(ms);
  await send("Page.stopScreencast");
  listeners.delete("Page.screencastFrame");
  const lines = [];
  frames.forEach((frame, i) => {
    const file = `${String(i).padStart(4, "0")}.jpg`;
    writeFileSync(join(folder, file), Buffer.from(frame.data, "base64"));
    const next = frames[i + 1];
    lines.push(`file '${file}'`, `duration ${next ? Math.max(0.001, next.at - frame.at).toFixed(4) : "0.5"}`);
  });
  if (frames.length > 0) lines.push(`file '${String(frames.length - 1).padStart(4, "0")}.jpg'`);
  writeFileSync(join(folder, "clip.txt"), `${lines.join("\n")}\n`);
  return frames.length;
}

async function clips() {
  const counts = {};
  await reduced(false);
  for (const variant of VARIANTS) {
    await size(1100, 740, 1);
    await open(1, variant, "&pane=friends");
    counts[`p1-open-back-${variant}`] = await record(`p1-open-back-${variant}`, async () => {
      await value(`(() => { const rows = document.querySelectorAll(".friends__open"); rows[rows.length - 1].scrollIntoView({ block: "center", behavior: "smooth" }); return true; })()`);
      await wait(900);
      await pressHere(`[...document.querySelectorAll(".friends__open")].at(-1)`);
      await wait(1200);
      await press(`document.querySelector(".page__head button")`);
    }, 1200);

    await open(2, variant, "&pane=profile&role=guest&namefail=1");
    counts[`p2-name-${variant}`] = await record(`p2-name-${variant}`, saveName, 1800);

    await open(3, variant, "&pane=sky");
    counts[`p3-sky-${variant}`] = await record(`p3-sky-${variant}`, skyFilled, 1200);

    await open(4, variant, "&pane=profile");
    counts[`p4-keys-${variant}`] = await record(`p4-keys-${variant}`, async () => {
      await value(`(${tab("profile")}).focus(), true`);
      await key("ArrowDown", "ArrowDown", 40);
      await key("ArrowDown", "ArrowDown", 40);
      await wait(80);
      await key("ArrowUp", "ArrowUp", 38);
      await wait(900);
      await press(tab("friends"));
      await wait(80);
      await press(tab("player"));
    }, 1200);
    await clean();
  }
  return counts;
}

// Start from the same stored state as every later run.
await clean();
const report = { at: new Date().toISOString(), what, scaling: "emulated (Emulation.setDeviceMetricsOverride)" };
if (what === "stills" || what === "quick" || what === "integrated" || what === "all") await stills();
if (what === "measure" || what === "all") report.measure = await measure();
if (what === "clips" || what === "all") report.clips = await clips();
await send("Emulation.clearDeviceMetricsOverride");
writeFileSync(join(out, `report-${what}.json`), JSON.stringify(report, null, 1));
console.log(JSON.stringify(report).slice(0, 4000));
socket.close();
