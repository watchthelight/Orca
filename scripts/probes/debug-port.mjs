// <wtl> project: orca | file: scripts/probes/debug-port.mjs | author: watchthelight </wtl>
//
// What the probes share for working in one of Orca's own windows. A debug build opens the
// WebView's debugging port on the loopback address when ORCA_DEV_DEBUG_PORT is set, and these
// helpers find the main window's page behind it and run a function there. These helpers drive
// Orca's own windows only. What Orca itself asks of a music player's page is in
// crates/players/src/attach (docs/decisions/0007-attach-to-the-players.md).

import { setTimeout as sleep } from "node:timers/promises";

/** The addresses of the pages the browser behind the port holds right now. */
export async function pages(port) {
  const answer = await fetch(`http://127.0.0.1:${port}/json/list`);
  const targets = await answer.json();
  return targets.filter((target) => target.type === "page");
}

/** Waits for the main window's page behind the debugging port and connects to it. */
export async function mainPage(port, patience = 40_000) {
  const until = Date.now() + patience;
  let seen = "nothing answered";
  while (Date.now() < until) {
    try {
      const held = await pages(port);
      const main = held.find(
        (target) => target.url.startsWith("http") && !target.url.includes("splash"),
      );
      seen = held.map((target) => target.url).join(", ") || "no pages";
      if (main !== undefined) {
        const socket = new WebSocket(main.webSocketDebuggerUrl);
        await new Promise((resolve, reject) => {
          socket.addEventListener("open", resolve, { once: true });
          socket.addEventListener("error", () => reject(new Error("the port refused")), {
            once: true,
          });
        });
        return { socket, address: main.url };
      }
    } catch (error) {
      seen = String(error?.message ?? error);
    }
    await sleep(250);
  }
  throw new Error(`no main window on port ${port} (${seen})`);
}

let asked = 0;

/**
 * Runs a function inside the page, as if a person had started it: a browser refuses some
 * things, a new window among them, to a script that nobody clicked for. Gives null when the
 * page went away before it answered: its window closed, or it moved to another document.
 */
export function inPage(socket, work, ...args) {
  asked += 1;
  const id = asked;
  return new Promise((resolve, reject) => {
    const expression = `(${work.toString()})(...${JSON.stringify(args)})`;
    const closed = () => resolve(null);
    socket.addEventListener("close", closed, { once: true });
    socket.addEventListener("message", function answer(event) {
      const message = JSON.parse(event.data);
      if (message.id !== id) return;
      socket.removeEventListener("message", answer);
      socket.removeEventListener("close", closed);
      if (message.error) resolve(null);
      else if (message.result.exceptionDetails !== undefined) {
        reject(new Error(`the page threw: ${message.result.exceptionDetails.text}`));
      } else resolve(message.result.result.value);
    });
    socket.send(
      JSON.stringify({
        id,
        method: "Runtime.evaluate",
        params: { expression, awaitPromise: true, returnByValue: true, userGesture: true },
      }),
    );
  });
}

/** Inside the page: is this Orca's document, loaded, with its way to the shell? */
export function ready() {
  return (
    document.readyState === "complete" && typeof window.__TAURI_INTERNALS__?.invoke === "function"
  );
}

/** Waits until the main page is Orca's own, loaded, and past its startup. */
export async function settled(socket) {
  for (let waited = 0; (await inPage(socket, ready)) !== true; waited += 250) {
    if (waited > 20_000) throw new Error("the main page never became ready");
    await sleep(250);
  }
  // Let the startup finish first: the splash window closes about now.
  await sleep(2000);
}
