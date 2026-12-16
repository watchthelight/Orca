// <wtl> project: orca | file: apps/desktop/src/splash/splash.ts | author: watchthelight </wtl>
// The loading window. It draws what the shell reports and nothing else: the bar only moves when
// a startup stage has really completed.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { newer, parseSnapshot, type Snapshot } from "../lib/startup";
import { startup as words } from "../strings/startup";
import { failureView, splashView, type SplashView } from "./view";

function need<T extends Element>(id: string, kind: new () => T): T {
  const found = document.getElementById(id);
  if (!(found instanceof kind)) throw new Error(`splash.html has no #${id} of the expected kind`);
  return found;
}

const root = need("splash", HTMLElement);
const label = need("label", HTMLElement);
const bar = need("bar", HTMLElement);
const detail = need("detail", HTMLElement);
const quit = need("quit", HTMLButtonElement);

let current: Snapshot | null = null;

function draw(view: SplashView): void {
  root.dataset["state"] = view.state;
  label.textContent = view.label;
  // Set through the style object: the page's content policy allows no inline style attributes.
  bar.style.setProperty("--progress", String(view.fraction));
  bar.setAttribute("aria-valuenow", String(view.percent));
  bar.setAttribute("aria-valuetext", view.valueText);
  detail.textContent = view.detail ?? "";
  // The window shows three lines of a notice. The tooltip holds all of it.
  detail.title = view.detail ?? "";
  detail.hidden = view.detail === null;
  quit.hidden = !view.canQuit;
}

function reason(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function accept(report: unknown): void {
  const next = parseSnapshot(report);
  if (next === null) {
    draw(failureView(current, words.badReport));
    return;
  }
  current = newer(current, next);
  draw(splashView(current));
}

quit.addEventListener("click", () => {
  invoke("quit_app").catch((error: unknown) => {
    const notice = words.cannotClose(reason(error));
    detail.textContent = notice;
    detail.title = notice;
    detail.hidden = false;
  });
});

// The browser's own menu (Back, Reload, Print) has no place on this window.
window.addEventListener("contextmenu", (event) => event.preventDefault());

/**
 * Resolves when the window has drawn what is in the document now. The first callback runs just
 * before that frame is drawn, the second one after it. A window that is not being drawn (one
 * that is fully covered, for example) gets no callbacks, and then nothing is reported.
 */
function drawn(): Promise<void> {
  return new Promise((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
  });
}

async function follow(): Promise<void> {
  try {
    // Subscribe before reading so a newer progress report wins even if the reply is late.
    await listen<unknown>("startup-progress", (event) => accept(event.payload));
    accept(await invoke<unknown>("startup_state"));
  } catch (error) {
    draw(failureView(current, words.unreachable(reason(error))));
  }

  // Finish layout and load the local mark and fonts before showing the window.
  // Waiting for a frame here would block a hidden WebView2.
  if (document.readyState !== "complete") {
    await new Promise<void>((resolve) => window.addEventListener("load", () => resolve(), { once: true }));
  }
  await document.fonts.ready;
  await invoke("splash_ready");
  // The shell holds the main window back until this report, so the stages that follow are
  // seen on the bar as they complete.
  await drawn();
  await invoke("splash_painted");
}

follow().catch((error: unknown) => {
  draw(failureView(current, words.unreachable(reason(error))));
});
