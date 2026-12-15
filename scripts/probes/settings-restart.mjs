// <wtl> project: orca | file: scripts/probes/settings-restart.mjs | author: watchthelight </wtl>
// Every setting through save and restart, in the real program (no laboratory) in the test
// machine, opened by scripts/vm/vm-session.ps1 with -Lab "" and a kept profile:
//
//   node scripts/probes/settings-restart.mjs <address:port> snap <file.json>
//   node scripts/probes/settings-restart.mjs <address:port> change <file.json>
//
// `snap` opens Settings and writes how every switch, choice and field of every category
// stands. `change` does the same, then turns every switch it may turn, takes the other
// choice, types a name and a place, and writes how they stand afterwards. Restart the program
// with the same profile (vm-session.ps1 -Restart -Profile <name>) and `snap` again: the two
// files should agree. Friends are left alone: their choices are kept by Orca's report
// service, and a test copy must not write there. Players are simulated and accounts are off.
import { writeFileSync } from "node:fs";

const [at, mode, file] = process.argv.slice(2);
if (at === undefined || (mode !== "snap" && mode !== "change") || file === undefined) {
  console.error("usage: node scripts/probes/settings-restart.mjs <address:port> snap|change <file.json>");
  process.exit(2);
}
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const list = await (await fetch(`http://${at}/json`)).json();
const target = list.find((one) => one.type === "page" && one.url.includes("tauri.localhost"));
if (target === undefined) throw new Error("no Orca page behind that port");
const socket = new WebSocket(target.webSocketDebuggerUrl);
let lastId = 0;
const waiting = new Map();
socket.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.id !== undefined) waiting.get(message.id)?.(message);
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

const PANES = ["profile", "player", "sky", "privacy", "updates", "help"];

// Into Settings from wherever the program stands.
for (let i = 0; i < 60; i += 1) {
  if (await value(`document.querySelector(".settings__pane") !== null`)) break;
  // A new profile starts with the intro: Skip it. Then the Settings button on Home.
  await value(`(() => {
    const all = [...document.querySelectorAll("button")];
    const b = all.find((one) => one.textContent.trim() === "Skip") ??
      all.find((one) => one.textContent.trim() === "Settings" || one.getAttribute("aria-label") === "Settings");
    if (b) b.click();
    return !!b;
  })()`);
  await wait(250);
}
if (!(await value(`document.querySelector(".settings__pane") !== null`))) throw new Error("Settings did not open");

const READ = `(() => [...document.querySelectorAll(".settings__pane input, .settings__pane select")]
  .filter((e) => e.offsetParent !== null)
  .map((e) => ({
    name: (e.closest("label")?.textContent ?? e.getAttribute("aria-label") ?? e.placeholder ?? "").trim().replace(/\\s+/g, " ").slice(0, 60),
    type: e.type,
    disabled: e.disabled,
    state: e.type === "checkbox" || e.type === "radio" ? e.checked : e.value,
  })))()`;

async function show(pane) {
  await value(`document.querySelectorAll(".settings__tab")[${["profile", "player", "sky", "friends", "privacy", "updates", "help"].indexOf(pane)}].click(), true`);
  await wait(700);
}

const before = {};
for (const pane of PANES) {
  await show(pane);
  before[pane] = await value(READ);
}
const result = { at: new Date().toISOString(), mode, before };

if (mode === "change") {
  const notes = {};
  for (const pane of PANES) {
    await show(pane);
    if (pane === "profile") {
      await value(`(() => { const f = document.querySelector(".settings__namerow input"); f.value = "Audit name"; f.dispatchEvent(new Event("input", { bubbles: true })); f.form.requestSubmit(); return true; })()`);
      await wait(600);
    }
    if (pane === "sky") {
      await value(`(() => { const b = document.querySelector(".settings__pane input[type=checkbox]"); if (!b.checked) b.click(); return true; })()`);
      await wait(400);
      await value(`(() => { const f = [...document.querySelectorAll(".settings__place input")]; const set = (e, t) => { e.value = t; e.dispatchEvent(new Event("input", { bubbles: true })); e.dispatchEvent(new Event("change", { bubbles: true })); }; set(f[0], "35.08"); set(f[1], "-106.65"); return f.length; })()`);
      await wait(400);
    }
    // Every other switch turns over once; the first radio not chosen is chosen.
    notes[pane] = await value(`(async () => {
      const turned = [];
      const boxes = [...document.querySelectorAll(".settings__pane input[type=checkbox]")].filter((e) => e.offsetParent !== null && !e.disabled);
      for (const box of boxes) {
        const name = box.closest("label")?.textContent.trim().replace(/\\s+/g, " ") ?? "";
        if (${JSON.stringify("sky")} === ${JSON.stringify(pane)} && /follow the sun/i.test(name)) continue;
        box.click();
        turned.push(name);
        await new Promise((r) => setTimeout(r, 500));
      }
      const radio = [...document.querySelectorAll(".settings__pane input[type=radio]")].find((e) => !e.checked && !e.disabled);
      if (radio) { radio.click(); turned.push("radio: " + (radio.closest("label")?.textContent.trim() ?? "")); }
      await new Promise((r) => setTimeout(r, 500));
      return turned;
    })()`);
  }
  result.turned = notes;
  const after = {};
  for (const pane of PANES) {
    await show(pane);
    after[pane] = await value(READ);
  }
  result.after = after;
  result.errors = await value(`[...document.querySelectorAll(".settings__problem, [role=alert]")].map((e) => e.textContent.trim()).filter(Boolean)`);
}
writeFileSync(file, JSON.stringify(result, null, 1));
console.log(JSON.stringify(result).slice(0, 3000));
socket.close();
