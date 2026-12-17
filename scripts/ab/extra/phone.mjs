// <wtl> project: orca | file: scripts/ab/extra/phone.mjs | author: watchthelight </wtl>
// 2.5.6's views of the phone panel (pod/WebControl.svelte), for scripts/ab/reference.mjs. The
// names are those of the native laboratory's states (crates/interface/src/lab/panels.rs), so
// `still <name>` and the picture taken here lay over each other.
//
// Each opens the laboratory's playing Pod and presses the phone button in the controls. What
// the shell would answer to `webcontrol_opened`, `webcontrol_start` and `webcontrol_stop` is
// answered by `stub` (reference.mjs answers the page's calls where they travel), with a
// made-up address on a home network, so that the code is the same picture in both programs
// and no server is started on any network. The address is `PHONE_URL` of lab/panels.rs: keep
// the two the same. Every call of the panel is answered, so none reaches the shell.
const URL = "http://192.168.1.20:41234/#a1b2c3d4e5f60718293a4b5c6d7e8f90"; // scan:allow a made-up address
const TOKEN = "a1b2c3d4e5f60718293a4b5c6d7e8f90"; // scan:allow a made-up token

const press = (selector, index = 0) =>
  `document.querySelectorAll(${JSON.stringify(selector)})[${index}]?.click()`;
const phone = press('button[aria-label="Control from a phone"]');
const named = (text) =>
  `[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === ${JSON.stringify(text)})?.click()`;

/** The source of `(command, args) => answer`: what `webcontrol_opened` says, and `start` for `webcontrol_start`. */
const stub = (opened, start) => `(command) => {
  if (command === "webcontrol_opened") return ${JSON.stringify(opened)};
  if (command === "webcontrol_start") return ${JSON.stringify(start)};
  if (command === "webcontrol_stop") return null;
  return undefined;
}`;

export const EXTRA = {
  phone: { lab: "playing", steps: [phone], stub: stub(null, null) },
  "phone-on": { lab: "playing", steps: [phone], stub: stub({ url: URL, token: TOKEN }, null) },
  // While a start is pending the panel shows both buttons disabled and "Starting..." under
  // them. The answer to `webcontrol_start` has to be held and never given, which needs the
  // `hold` answer in reference.mjs; `{ hold: true }` stands for it.
  "phone-starting": { lab: "playing", steps: [phone, named("Same Wi-Fi")], stub: stub(null, { hold: true }) },
  "phone-failed": {
    lab: "playing",
    steps: [phone, named("Same Wi-Fi")],
    stub: stub(null, { reject: "The network is not there." }),
  },
};
