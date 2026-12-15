// <wtl> project: orca | file: scripts/motion/layout-shift.mjs | author: watchthelight </wtl>
// Lists every movement of something already on show in an Orca page: the browser's own
// "layout-shift" records, with the element that moved, where it stood and where it stands.
// Content that arrives late and pushes other content is what this finds.
//
//   node scripts/motion/layout-shift.mjs --port 9380 --lab "settings&pane=profile&slow=300"
//   node scripts/motion/layout-shift.mjs --port 9380 --reload
//   node scripts/motion/layout-shift.mjs --port 9380 --press ".friends__open"
//   node scripts/motion/layout-shift.mjs --port 9380 --press "text=Settings" --press "text=Profile"
//   node scripts/motion/layout-shift.mjs --port 9380 --press "text=Add tracks" --type "sweden"
//
// --lab goes to a state of the design laboratory (development pages), --reload loads the page
// that is open again, --press presses a control (a selector, or "text=<its words or name>") and watches
// what follows, --type writes into the field that has the keyboard, and --watch only looks.
// Several of them run in the order given, each with its own list. --ms is how long each is
// watched (2000). --all also lists what moved out of sight: inside something
// transparent, hidden or inert, such as the closed sun dial.
//
// A shift within half a second of a press is marked "after a press": the browser counts those
// as expected, and whether one is right is for the reader to judge. The window has to be on
// show: a hidden page draws nothing and reports nothing. It reads the page only.
//
// Exit code 1 when a movement in sight was found, else 0.
const args = process.argv.slice(2);
const steps = [];
let port = null;
let ms = 2000;
let all = false;
for (let at = 0; at < args.length; at += 1) {
  const arg = args[at];
  if (arg === "--port") port = Number(args[(at += 1)]);
  else if (arg === "--ms") ms = Number(args[(at += 1)]);
  else if (arg === "--all") all = true;
  else if (arg === "--reload") steps.push({ kind: "reload" });
  else if (arg === "--lab") steps.push({ kind: "lab", what: args[(at += 1)] });
  else if (arg === "--press") steps.push({ kind: "press", what: args[(at += 1)] });
  else if (arg === "--type") steps.push({ kind: "type", what: args[(at += 1)] });
  else if (arg === "--watch") steps.push({ kind: "watch" });
  else throw new Error(`unknown argument: ${arg}`);
}
if (!Number.isInteger(port) || steps.length === 0) {
  console.error("usage: layout-shift.mjs --port <debug port> [--ms 2000] [--all] (--lab <state> | --reload | --press <control> | --type <text> | --watch)...");
  process.exit(2);
}

const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const target = targets.find((entry) => entry.type === "page" && /localhost:1420|tauri\.localhost/.test(entry.url));
if (target === undefined) throw new Error(`no Orca page on port ${port}`);
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((opened) => socket.addEventListener("open", opened));
let last = 0;
const waiting = new Map();
socket.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.id !== undefined) waiting.get(message.id)?.(message);
});
const send = (method, params = {}) =>
  new Promise((answered) => {
    last += 1;
    waiting.set(last, answered);
    socket.send(JSON.stringify({ id: last, method, params }));
  });
const evaluate = async (expression) => {
  const answer = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (answer.result.exceptionDetails !== undefined) throw new Error(answer.result.exceptionDetails.exception?.description ?? "the page threw");
  return answer.result.result.value;
};
const sleep = (time) => new Promise((done) => setTimeout(done, time));

// Runs in the page. Keeps the records in window.__orcaShifts; a second start empties the list.
const watcher = `(() => {
  window.__orcaShifts = [];
  if (window.__orcaShiftWatch) return;
  window.__orcaShiftWatch = true;
  const nameOf = (node) => {
    if (!node) return "(gone)";
    const element = node.nodeType === 1 ? node : node.parentElement;
    if (!element) return "(text)";
    const classes = (typeof element.className === "string" ? element.className : "")
      .split(" ").filter((name) => name && !name.startsWith("svelte-")).slice(0, 2).join(".");
    return element.tagName.toLowerCase() + (classes ? "." + classes : "") + (node.nodeType !== 1 ? " (its text)" : "");
  };
  const seen = (node) => {
    for (let element = node && (node.nodeType === 1 ? node : node.parentElement); element; element = element.parentElement) {
      const style = getComputedStyle(element);
      if (element.inert || style.visibility === "hidden" || Number(style.opacity) === 0) return false;
    }
    return true;
  };
  const box = (rect) => Math.round(rect.x) + "," + Math.round(rect.y) + " " + Math.round(rect.width) + "x" + Math.round(rect.height);
  new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) {
      window.__orcaShifts.push({
        at: Math.round(entry.startTime),
        value: Number(entry.value.toFixed(4)),
        pressed: entry.hadRecentInput,
        moved: entry.sources.map((source) => ({
          what: nameOf(source.node),
          seen: seen(source.node),
          from: box(source.previousRect),
          to: box(source.currentRect),
        })),
      });
    }
  }).observe({ type: "layout-shift", buffered: false });
})();`;

const press = (what) => `(() => {
  const wanted = ${JSON.stringify(what)};
  let control = null;
  if (wanted.startsWith("text=")) {
    const words = wanted.slice(5);
    control = [...document.querySelectorAll("button, [role=tab], [role=radio], a")].find(
      (element) =>
        (element.textContent.trim() === words || element.getAttribute("aria-label") === words) &&
        element.getClientRects().length > 0 &&
        element.closest("[inert]") === null,
    ) ?? null;
  } else {
    control = document.querySelector(wanted);
  }
  if (control === null) return null;
  const rect = control.getBoundingClientRect();
  return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
})()`;

await send("Page.enable");
const kept = await send("Page.addScriptToEvaluateOnNewDocument", { source: watcher });
let found = 0;
for (const step of steps) {
  let title;
  if (step.kind === "press") {
    await evaluate(watcher);
    const at = await evaluate(press(step.what));
    if (at === null) {
      console.log(`press ${step.what}: no such control on show`);
      continue;
    }
    // A real press, so that the browser knows the movement that follows was asked for.
    for (const type of ["mousePressed", "mouseReleased"]) {
      await send("Input.dispatchMouseEvent", { type, x: at.x, y: at.y, button: "left", clickCount: 1 });
    }
    title = `press ${step.what}`;
  } else if (step.kind === "type") {
    await evaluate(watcher);
    await send("Input.insertText", { text: step.what });
    title = `type ${step.what}`;
  } else if (step.kind === "watch") {
    await evaluate(watcher);
    title = "watch";
  } else if (step.kind === "lab") {
    const origin = new URL(target.url).origin;
    await send("Page.navigate", { url: `${origin}/index.html?lab=${step.what}` });
    title = `lab ${step.what}`;
  } else {
    await send("Page.reload");
    title = "reload";
  }
  await sleep(ms + 600);
  const shifts = (await evaluate("JSON.stringify(window.__orcaShifts ?? [])").then(JSON.parse))
    .map((shift) => ({ ...shift, moved: shift.moved.filter((source) => all || source.seen) }))
    .filter((shift) => shift.moved.length > 0);
  const inSight = shifts.filter((shift) => shift.moved.some((source) => source.seen));
  found += inSight.filter((shift) => !shift.pressed).length;
  console.log(`${title}: ${inSight.length} movement(s) in sight${all ? `, ${shifts.length - inSight.length} out of sight` : ""}`);
  for (const shift of shifts) {
    console.log(`  ${shift.at} ms  ${shift.value}${shift.pressed ? "  after a press" : ""}`);
    for (const source of shift.moved.slice(0, 6)) {
      console.log(`      ${source.what}${source.seen ? "" : " (out of sight)"}  ${source.from} -> ${source.to}`);
    }
  }
}
await send("Page.removeScriptToEvaluateOnNewDocument", { identifier: kept.result.identifier });
process.exit(found > 0 ? 1 : 0);
