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

// What the program is asked for while an install shows its progress: a newer version, and an
// install that never ends. The page's listener for the install's steps is noted when it is made
// and told a step by `told`.
const installStub = `(command, args) => {
  if (command === "plugin:event|listen" && args.event === "update-progress") {
    (window.__orcaUp = window.__orcaUp || []).push(args.handler);
    return undefined;
  }
  if (command === "update_check") return { current: "2.5.6", latest: "2.6.0", installable: true };
  if (command === "update_install") return new Promise(() => {});
  return undefined;
}`;
const told = (step, received, total) =>
  `(window.__orcaUp || []).forEach((id) => window["_" + id]?.({ event: "update-progress", id: 1, payload: ${JSON.stringify({ step, received, total })} }))`;

// The license text of crates/interface/src/lab/settings_more.rs (`LICENSE_SAMPLE`).
const LICENSES = [
  'Permission is hereby granted, free of charge, to any person obtaining a copy',
  'of this software and associated documentation files (the "Software"), to deal',
  'in the Software without restriction, including without limitation the rights',
  'to use, copy, modify, merge, publish, distribute, sublicense, and/or sell',
  'copies of the Software, and to permit persons to whom the Software is',
  'furnished to do so, subject to the following conditions:',
  '',
  'The above copyright notice and this permission notice shall be included in all',
  'copies or substantial portions of the Software.',
  '',
  'THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR',
  'IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,',
  'FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE',
  'AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER',
  'LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,',
  'OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE',
  'SOFTWARE.',
].join("\n");
const licensesStub = `(command) => command === "license_notices" ? ${JSON.stringify(LICENSES)} : undefined`;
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
const accountsStub = (spotify, discord) => `(command) => {
  if (command === "accounts") return [
    { player: "spotify", through_player: true, available: true, signed_in: ${spotify}, waiting: false },
    { player: "tidal", through_player: false, available: true, signed_in: false, waiting: false },
  ];
  if (command === "discord_account") return { available: true, signed_in: ${discord}, waiting: false };
  if (command === "avatar_get") return null;
  return undefined;
}`;

export const EXTRA = {
  "settings-picture-signed-out": { lab: "settings", stub: accountsStub(false, false), steps: [] },
  "settings-picture-discord": { lab: "settings", stub: accountsStub(true, true), steps: [] },
  "logs-text": { lab: "logs", stub: logsStub, steps: [openDetails, typeNote] },
  "settings-licenses": { lab: "settings", stub: licensesStub, steps: [tab(6), button("Show licenses")] },
  "settings-privacy-policy": { lab: "settings", steps: [tab(4), opens("privacy")] },
  "settings-terms": { lab: "settings", steps: [tab(4), opens("terms")] },
  "settings-usage-open": { lab: "settings", stub: usageStub, steps: [tab(4), press(".settings__details summary")] },
  "settings-friend-settings": { lab: "settings", steps: [tab(3), opens("friend-settings")] },
  // The first friend of the laboratory's list, Kai, whose numbers the laboratory makes up.
  "settings-friend-page": { lab: "settings", steps: [tab(3), press(".friends__open", 0)] },
  "settings-sky-on": {
    lab: "settings",
    steps: [tab(2), press(".settings__switch input", 0)],
  },
  "settings-sky-placed": {
    lab: "settings",
    steps: [
      tab(2),
      press(".settings__switch input", 0),
      type(".settings__coord input", 0, "40.7128"),
      type(".settings__coord input", 1, "-74.006"),
    ],
  },
  "settings-updates-installing": {
    lab: "settings",
    stub: installStub,
    steps: [tab(5), button("Check for updates"), button("Install version 2.6.0"), told("downloading", 3355443, 8388608)],
  },
};
