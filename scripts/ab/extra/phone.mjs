// <wtl> project: orca | file: scripts/ab/extra/phone.mjs | author: watchthelight </wtl>
// 2.5.6's views of the phone panel (pod/WebControl.svelte), for scripts/ab/reference.mjs. The
// names are those of the native laboratory's states (crates/interface/src/lab/panels.rs), so
// `still <name>` and the picture taken here lay over each other.
//
// Each opens the laboratory's playing Pod and presses the phone button in the controls. What
// the shell would answer to `webcontrol_opened` and `webcontrol_start` is faked by a first step
// that lays answers over `invoke`, with a made-up address on a home network, so that the code
// is the same picture in both programs and no server is started on any network. The address is
// `PHONE_URL` of lab/panels.rs: keep the two the same.
const URL = "http://192.168.1.20:41234/#a1b2c3d4e5f60718293a4b5c6d7e8f90"; // scan:allow a made-up address
const TOKEN = "a1b2c3d4e5f60718293a4b5c6d7e8f90"; // scan:allow a made-up token

const press = (selector, index = 0) =>
  `document.querySelectorAll(${JSON.stringify(selector)})[${index}]?.click()`;
const phone = press('button[aria-label="Control from a phone"]');
const named = (text) =>
  `[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === ${JSON.stringify(text)})?.click()`;

/**
 * What the shell answers, as the source of `(command, args) => answer`. Every call of the
 * panel gets an answer here, so that none reaches the shell and no server is started:
 * `webcontrol_start` never answers or refuses.
 */
const stub = (opened, start) => `(command) => {
  if (command === "webcontrol_opened") return ${JSON.stringify(opened)};
  if (command === "webcontrol_start") return ${start};
  if (command === "webcontrol_stop") return null;
  return undefined;
}`;

// reference.mjs lays `stub` over the page's calls before it loads, and that did not take hold
// for these views (the shell's own start ran in the first capture). So the first step lays the
// answers over `invoke` once the page is up: the page's `invoke` reads
// `window.__TAURI_INTERNALS__.invoke` at every call.
const lay = (source) => `(() => {
  const stub = (${source});
  const internals = window.__TAURI_INTERNALS__;
  if (!internals || internals.__phoneStubbed) return;
  const real = internals.invoke.bind(internals);
  internals.invoke = (command, args, options) => {
    const answer = stub(command, args ?? {});
    return answer === undefined ? real(command, args, options) : Promise.resolve(answer);
  };
  internals.__phoneStubbed = true;
})()`;

const never = "({ then() {} })";
const refused = `({ then(_, reject) { reject("The network is not there."); } })`;

export const EXTRA = {
  phone: { lab: "playing", steps: [lay(stub(null, never)), phone] },
  "phone-on": { lab: "playing", steps: [lay(stub({ url: URL, token: TOKEN }, never)), phone] },
  "phone-starting": { lab: "playing", steps: [lay(stub(null, never)), phone, named("Same Wi-Fi")] },
  "phone-failed": { lab: "playing", steps: [lay(stub(null, refused)), phone, named("Same Wi-Fi")] },
};
