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

export const EXTRA = {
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
