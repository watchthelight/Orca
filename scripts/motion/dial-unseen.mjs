// <wtl> project: orca | file: scripts/motion/dial-unseen.mjs | author: watchthelight </wtl>
// Whether the sun dial's rehearsal (apps/desktop/src/chrome/Sundial.svelte, "The rehearsal" in
// docs/design/sun-dial-frames.md) can be seen. The dial draws itself once, unseen, a moment
// after the page starts. This loads the page again, takes a picture of the window as often as
// it can while the unseen dial works, one more when it is done, and counts the pictures that
// are not that last one byte for byte.
//
//   node scripts/motion/dial-unseen.mjs <address:port> <folder>
//
// The port is the one of a debug build of Orca (`ORCA_DEV_DEBUG_PORT`), on a screen where
// nothing moves by itself (Home, by day). The pictures go to the folder, which stays outside
// the repository. No pointer moves, no player is touched and no Pod is made. Prints one JSON
// object.
import { mkdirSync, writeFileSync } from "node:fs";

const [at, out] = process.argv.slice(2);
if (at === undefined || out === undefined) {
  console.error("usage: node scripts/motion/dial-unseen.mjs <address:port> <folder>");
  process.exit(2);
}
mkdirSync(out, { recursive: true });
const wait = (ms) => new Promise((done) => setTimeout(done, ms));

const version = await (await fetch(`http://${at}/json/version`)).json();
const socket = new WebSocket(version.webSocketDebuggerUrl);
let lastId = 0;
const waiting = new Map();
const thrown = [];
socket.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.id !== undefined) waiting.get(message.id)?.(message);
  else if (message.method === "Runtime.exceptionThrown") {
    thrown.push(message.params.exceptionDetails.exception?.description ?? "the page threw");
  }
});
await new Promise((opened) => socket.addEventListener("open", opened));
const call = (method, params = {}, sessionId) =>
  new Promise((resolve, reject) => {
    lastId += 1;
    waiting.set(lastId, (message) =>
      message.error ? reject(new Error(`${method}: ${message.error.message}`)) : resolve(message.result),
    );
    socket.send(JSON.stringify({ id: lastId, method, params, sessionId }));
  });
const { targetInfos } = await call("Target.getTargets");
const target = targetInfos.find((one) => one.type === "page" && /^(http|tauri)/.test(one.url));
if (target === undefined) {
  console.error("no page of Orca on that port");
  process.exit(1);
}
const { sessionId } = await call("Target.attachToTarget", { targetId: target.targetId, flatten: true });
const send = (method, params = {}) => call(method, params, sessionId);
const value = async (expression) =>
  (await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result.value;
const picture = async () => Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64");

await send("Runtime.enable");
await send("Page.enable");
await send("Page.reload");
await wait(700);

const state = () =>
  value(`(() => {
    const dial = document.querySelector(".sundial");
    if (dial === null) return null;
    return { done: dial.dataset.rehearsed === "true", working: document.querySelector(".sundial__rehearsal") !== null };
  })()`);

const during = [];
const began = Date.now();
let doneAfterMs = null;
while (Date.now() - began < 30_000) {
  const now = await state();
  if (now?.working) during.push(await picture());
  else if (now?.done) {
    doneAfterMs = Date.now() - began;
    break;
  } else await wait(50);
}
await wait(500);
const after = await picture();
writeFileSync(`${out}/after.png`, after);
let differ = 0;
during.forEach((one, index) => {
  if (one.equals(after)) return;
  differ += 1;
  writeFileSync(`${out}/differs-${String(index).padStart(3, "0")}.png`, one);
});
console.log(JSON.stringify({ rehearsedAfterMs: doneAfterMs, pictures: during.length, differ, thrown }));
process.exit(0);
