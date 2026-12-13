// <wtl> project: orca | file: apps/desktop/src/main.ts | author: watchthelight </wtl>
// Entry of the interface. It builds the main window's screen. The screen itself tells the shell
// when it is ready to be shown (App.svelte).
import { mount } from "svelte";
import App from "./App.svelte";
import { logPage } from "./lib/shell";

// An error nothing in the page caught goes to Orca's log, where "Send logs" can carry it.
window.addEventListener("error", (event) => {
  logPage("error", `${event.message} at ${event.filename}:${event.lineno}:${event.colno}`);
});
window.addEventListener("unhandledrejection", (event) => {
  const reason = event.reason instanceof Error ? event.reason.stack ?? event.reason.message : String(event.reason);
  logPage("error", `unhandled rejection: ${reason}`);
});

const target = document.getElementById("app");
if (target === null) throw new Error("index.html has no #app element");

// The design laboratory shows any screen in any state from made-up data. It exists on the
// development server only: a built page has no laboratory in it, whatever its address says.
const lab = import.meta.env.DEV ? new URLSearchParams(location.search).get("lab") : null;
if (lab === null) {
  mount(App, { target });
} else {
  const { default: Lab } = await import("./lab/Lab.svelte");
  mount(Lab, { target, props: { state: lab } });
}

// The browser's own menu (Back, Reload, Print) has no place in the app.
window.addEventListener("contextmenu", (event) => event.preventDefault());
