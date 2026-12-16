// <wtl> project: orca | file: apps/desktop/src/lib/remotetheme.ts | author: watchthelight </wtl>
// The app's look, for the phone of Web Control to wear (crates/app/src/webcontrol.rs). The live
// sky, the dial and the cover choice all end in CSS on this page, so what the phone needs is read
// from there: the six colours of the sky, the ground under a cover, and the foreground, rule and
// solid colours of the window. It is sent to the shell only when it changed, and the shell
// hands it to the phone with every state, so the phone follows within about a second.
import { webControlTheme } from "./shell";

export interface RemoteTheme {
  /** The static Sunrise, the live sky (or a time held on the dial), or a cover as the light. */
  mode: "sunrise" | "sky" | "cover";
  /** Whether the ink is pale: at night, or over a cover. */
  dark: boolean;
  stops: string[];
  ground: string;
  fg: string;
  fgSoft: string;
  rule: string;
  ruleSoft: string;
  solid: string;
  onSolid: string;
}

const STOPS = ["--sun-light", "--sun-pale", "--sun-ivory", "--sun-apricot", "--sun-peach", "--sun-blush"];

/** What the window wears now. */
export function readTheme(): RemoteTheme | null {
  const app = document.querySelector<HTMLElement>(".app");
  if (app === null) return null;
  const root = getComputedStyle(document.documentElement);
  const own = getComputedStyle(app);
  const read = (style: CSSStyleDeclaration, name: string): string => style.getPropertyValue(name).trim();
  const cover = app.dataset.env === "luminous";
  const sky = document.documentElement.dataset.sky ?? null;
  return {
    mode: cover ? "cover" : sky === null ? "sunrise" : "sky",
    dark: cover || sky === "night",
    stops: STOPS.map((name) => read(root, name)),
    ground: read(own, "--art-ground") || read(root, "--art-ground"),
    fg: read(own, "--fg"),
    fgSoft: read(own, "--fg-soft"),
    rule: read(own, "--rule"),
    ruleSoft: read(own, "--rule-soft"),
    solid: read(own, "--solid"),
    onSolid: read(own, "--on-solid"),
  };
}

/** How often the look is read. The sky fades over two seconds, so the phone sees the fade in
 *  a few steps and eases between them itself. */
const EVERY_MS = 400;

/** Reads the look every moment and tells the shell when it changed. Returns the stop. */
export function startRemoteTheme(): () => void {
  let told = "";
  const timer = setInterval(() => {
    const theme = readTheme();
    if (theme === null) return;
    const text = JSON.stringify(theme);
    if (text === told) return;
    told = text;
    void webControlTheme(theme).catch(() => {
      told = "";
    });
  }, EVERY_MS);
  return () => clearInterval(timer);
}
