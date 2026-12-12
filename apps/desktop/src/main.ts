// <wtl> project: orca | file: apps/desktop/src/main.ts | author: watchthelight </wtl>
// Entry of the interface. It builds the screen, then tells the shell, which is the last startup
// stage the loading window waits for.
import { invoke } from "@tauri-apps/api/core";
import { mount } from "svelte";
import App from "./App.svelte";

const target = document.getElementById("app");
if (target === null) throw new Error("index.html has no #app element");

mount(App, { target });

// The browser's own menu (Back, Reload, Print) has no place in the app.
window.addEventListener("contextmenu", (event) => event.preventDefault());

// The window is still hidden at this point, so this must not wait for a frame: a hidden window
// is never given one. If the report fails, the loading window says after ten seconds that the
// interface has not reported in.
invoke("interface_ready").catch((error: unknown) => {
  console.error("could not tell the shell that the interface is ready", error);
});
