// <wtl> project: orca | file: scripts/ab/extra/settings.mjs | author: watchthelight </wtl>
// The views of Settings beyond its seven tabs, for scripts/ab/reference.mjs: each key is the
// name of the native laboratory state it is laid over (crates/interface/src/lab/settings_more.rs),
// `lab` is the 2.5.6 laboratory state it starts from and `steps` are what a person presses to
// get there. `stub` answers the program's calls with made-up values, so no service is asked
// and no browser opens.
const press = (selector, index = 0) =>
  `document.querySelectorAll(${JSON.stringify(selector)})[${index}]?.click()`;
const button = (text) =>
  `[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === ${JSON.stringify(text)})?.click()`;
// A text typed into a field the way a person leaves it: the page's own `input` and `change`.
const type = (selector, index, text) => `(() => {
  const el = document.querySelectorAll(${JSON.stringify(selector)})[${index}];
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(el, ${JSON.stringify(text)});
  el.dispatchEvent(new Event("input", { bubbles: true }));
  el.dispatchEvent(new Event("change", { bubbles: true }));
})()`;
const tab = (index) => press('[role="tab"]', index);

// Usage counts on, with something counted (`USAGE_SAMPLE`).
const usageStub = `(command) => command === "usage_state"
  ? { enabled: true, preview: { pods: [], searches: 2, links_pasted: 0, compact_player: 1, crashes: 0 } }
  : undefined`;
const opens = (what) => press(`[data-opens="${what}"]`);

// The log of crates/interface/src/lab/settings_more.rs (`LOG_SAMPLE`), as the dialog reads it.
const LOG = [
  "12:00:01 INFO orca::shell started",
  "12:00:02 INFO orca::players looked for the players",
  "12:00:03 WARN orca::update the check did not answer",
  "",
].join("\n");
const logsStub = `(command) => {
  if (command === "logs_preview") return ${JSON.stringify({ version: "2.5.6", windows_build: "26200", log: LOG })};
  return undefined;
}`;
// The note typed the way a person types it: the page's own \`input\` event on the box.
const typeNote = `(() => {
  const el = document.querySelector("#logs-note");
  if (!el) return "no box";
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(el, "The queue skipped two songs.");
  el.dispatchEvent(new Event("input", { bubbles: true }));
  return "typed";
})()`;
const openDetails = `(() => { const d = document.querySelector(".report__details"); if (d) d.open = true; })()`;

// Accounts as the page reads them (lib/shell.ts parseAccounts): Spotify through its app, TIDAL
// not signed in, and Discord's own state.
// The Lab draws the person's color from localStorage, at random when none is kept; native's
// laboratory uses hue 30. It is kept here, before the page's first load, so that no reload is
// needed and the sky the Lab was started with stays.
const accountsStub = (spotify, discord) => `(() => {
try { localStorage.setItem("orca.hue", "30"); } catch {}
return (command) => {
  if (command === "accounts") return [
    { player: "spotify", through_player: true, available: true, signed_in: ${spotify}, waiting: false },
    { player: "tidal", through_player: false, available: true, signed_in: false, waiting: false },
  ];
  if (command === "discord_account") return { available: true, signed_in: ${discord}, waiting: false };
  if (command === "avatar_get") return null;
  return undefined;
};
})()`;

export const EXTRA = {
  // The Lab's own accounts (`desk.list`: Spotify signed in, the rest not) cannot be changed from
  // outside, so only Discord's state is made up here.
  "settings-picture-signed-out": { lab: "settings", stub: accountsStub(true, false), steps: [] },
  "settings-picture-discord": { lab: "settings", stub: accountsStub(true, true), steps: [] },
  "logs-text": { lab: "logs", stub: logsStub, steps: [openDetails, typeNote] },
  // The Lab wish licenses=1 (apps/desktop/src/lab/Lab.svelte) has the license reader answer with
  // the text of LICENSE_SAMPLE, so the view shows.
  "settings-licenses": { lab: "settings&licenses=1", steps: [tab(6), button("Show licenses")] },
  // The Lab wish install=pending finds version 2.6.0 that can be installed and never ends the
  // install; the Lab tells a download 40 percent through (3.2 of 8.0 MB) 400 ms after it begins.
  "settings-updates-installing": {
    lab: "settings&install=pending",
    steps: [tab(5), button("Check for updates"), button("Install version 2.6.0")],
  },
  "settings-privacy-policy": { lab: "settings", steps: [tab(4), opens("privacy")] },
  "settings-terms": { lab: "settings", steps: [tab(4), opens("terms")] },
  "settings-usage-open": { lab: "settings", stub: usageStub, steps: [tab(4), press(".settings__details summary")] },
  "settings-friend-settings": { lab: "settings", steps: [tab(3), opens("friend-settings")] },
  // The first friend of the laboratory's list, Kai, whose numbers the laboratory makes up.
  "settings-friend-page": { lab: "settings", steps: [tab(3), press(".friends__open", 0)] },
  "settings-sky-on": {
    lab: "settings",
    // The sky changes slowly (an ambient transition) when the switch releases the Lab's sun, so
    // the view is taken after three pauses of 1.5 s more.
    steps: [tab(2), press(".settings__switch input", 0), "0", "0", "0"],
  },
  // The clock is fixed (reference.mjs `clock`) so the live sky of the place is the same on every
  // run; compare.py draws the still at the same instant and place. Without a place the sky is
  // the static Sunrise whatever the clock (settings-sky-on: `still --sky 7`).
  "settings-sky-placed": {
    lab: "settings",
    clock: "2026-12-16T12:00:00Z",
    steps: [
      tab(2),
      press(".settings__switch input", 0),
      type(".settings__coord input", 0, "40.7128"),
      type(".settings__coord input", 1, "-74.006"),
    ],
  },
};
