// <wtl> project: orca | file: apps/desktop/src/main.ts | author: watchthelight </wtl>
// Entry of the interface. It builds the main window's screen. The screen itself tells the shell
// when it is ready to be shown (App.svelte).
import { mount } from "svelte";
import App from "./App.svelte";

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
