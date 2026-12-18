// <wtl> project: orca | file: scripts/ab/extra/screens.mjs | author: watchthelight </wtl>
// Views of the smaller gaps of the native interface, for scripts/ab/reference.mjs: the sun dial's
// panel in its other states, the intro's own pages, Home while a Pod is made, Join's list of
// Pods, Friends' notices, the crash report with a note, and the chat with a line kept. The names
// are the names of the native laboratory states (crates/interface/src/lab/gaps.rs).

const type = (selector, text) =>
  `(() => { const el = document.querySelector(${JSON.stringify(selector)});
    const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), "value").set;
    set.call(el, ${JSON.stringify(text)}); el.dispatchEvent(new Event("input", { bubbles: true })); })()`;
const press = (selector, index = 0) =>
  `document.querySelectorAll(${JSON.stringify(selector)})[${index}]?.click()`;
const pressText = (text) =>
  `[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === ${JSON.stringify(text)})?.click()`;

// What the service lists under Join a Pod, as crates/interface/src/lab/gaps.rs lists it. The
// page asks `friends_state` first and `listed_pods` when friends are on.
const listedStub = `(command) => {
  if (command === "friends_state")
    return { on: true, show_online: true, list_pod: false, share_stats: false, id: "lab", chosen: true };
  if (command === "listed_pods") {
    const host = (id, name, hue) => ({ id, name, hue, has_picture: false });
    return [
      { host: host("h1", "Maya", 200), provider: "spotify", people: 2, seats: 8, friend: true },
      { host: host("h2", "Jonas", 40), provider: "tidal", people: 8, seats: 8, friend: false },
      { host: host("h3", "Priya", 300), provider: "youtube_music", people: 3, seats: 8, friend: false },
    ];
  }
  return undefined;
}`;

const sendRequest = [type('input[aria-label="Friend code"]', "KVXPQMRT"), pressText("Send request")];

const next = pressText("Next");

export const EXTRA = {
  // Pod Chat with pictures: everybody's but the third seat's (the lab wish `faces=1`; the native
  // laboratory's `chat-faces`).
  "chat-faces": { lab: "playing&panel=chat&faces=1", steps: [] },
  // The Pod refuses chat lines in this laboratory state, so the line stays in the field and the
  // page says so under it (pod/Chat.svelte, `failed`).
  "chat-kept": {
    lab: "playing&panel=chat&refuse=chat",
    steps: [
      type('input[aria-label="Message everyone in the Pod"]', "see you at the next one"),
      press('button[aria-label="Send"]'),
    ],
  },
  // The crash report with a note and a reply address typed in
  // (crates/interface/src/lab/extras.rs, NOTE and REPLY).
  "crash-typed": {
    lab: "crash",
    steps: [
      type(
        "#crash-note",
        "I pressed Next while a Pod was starting and the window went away.\nIt has happened twice today.",
      ),
      type("#crash-reply", "listener@example.com"),
    ],
  },
  // The intro of somebody who saw an earlier one: the new pages only, which is the sky
  // (the laboratory's `returning` wish).
  "intro-new": { lab: "intro&returning", steps: [] },
  // A choice on the intro's pages, as it stands once made. The calls that would reach the
  // program (the report service, the usage counts) are answered with made-up answers.
  "intro-friends-yes": {
    lab: "intro",
    steps: [next, next, next, pressText("Use friends")],
    stub: `(command) => command === "friends_set"
      ? { on: true, show_online: false, list_pod: false, share_stats: false, id: "lab", chosen: true }
      : undefined`,
  },
  "intro-terms": { lab: "intro", steps: [next, next, next, next, pressText("terms of use")] },
  "intro-privacy-read": { lab: "intro", steps: [next, next, next, next, pressText("privacy policy")] },
  "intro-usage-on": {
    lab: "intro",
    steps: [next, next, next, next, press('input[type="checkbox"]')],
    stub: `(command) => command === "usage_set" ? null : command === "usage_state" ? { enabled: false } : undefined`,
  },
  // The dial's panel with the sun moved and kept: take this with `--night 0` on both sides
  // (reference.mjs holds the sun at midnight, and the panel says so and offers Back to Sunrise;
  // native: `still dial-moved out.png --night 0`).
  "dial-moved": { lab: "home", steps: [press('button[aria-label="Sky"]')] },
  // A Pod being made: the laboratory's `starting` state, after the page has said it waits.
  "home-creating": { lab: "starting", steps: [] },
  "join-busy": {
    lab: "join-busy",
    steps: [],
    stub: `(command) => command === "friends_state"
      ? { on: true, show_online: true, list_pod: false, share_stats: false, id: "lab", chosen: true }
      : command === "listed_pods" ? [] : undefined`,
  },
  "join-listed": { lab: "join", steps: [], stub: listedStub },
  // A request that went out (the laboratory's friends desk answers it with "sent"), then one
  // after which the list cannot be read again (`stale=1`), and one the service says made the
  // two friends (`already=1`).
  "friends-sent": { lab: "friends", steps: sendRequest },
  "friends-stale": { lab: "friends&stale=1", steps: sendRequest },
  "friends-already": { lab: "friends&already=1", steps: sendRequest },
  // Last on purpose: the page keeps the place it was given (`sky.live`, `sky.lat`, `sky.lon`) in
  // its storage, which the next view of the same run would find. Windows is not asked: the
  // call is answered here.
  "intro-sky-on": {
    lab: "intro",
    // Two pauses more: the sky eases over 2 s (`--t-sky`) and is taken when it has arrived.
    steps: [next, next, pressText("Use my location"), "0", "0"],
    stub: `(command) => command === "sky_locate" ? [52.5, 13.4] : undefined`,
    // The sky is live after the press: its clock is fixed so it is the same on every run
    // (`still intro-sky-on --live 1797422400 --place 52.5,13.4` draws the same instant).
    clock: "2026-12-16T12:00:00Z",
    tz: "Europe/Berlin",
  },
};
