// <wtl> project: orca | file: scripts/ab/extra/queue.mjs | author: watchthelight </wtl>
// The Pod's queue as 2.5.6 draws it, for the views of crates/interface/src/lab/queue.rs (the
// same names): a long list, the list scrolled, a row pointed at, the words a row may carry, the
// form for a link, and a row in the hand. `queue=N` makes the laboratory's made-up queue.
//
// The picture is taken with the pointer in a corner and the focus taken away, so a row that is
// pointed at is made to look so by inline styles (the wash of `.row:hover` and the actions of
// `.row:hover .row__actions`), and a row in the hand by the events the grip listens for, with
// `setPointerCapture` laid over (the page has no pointer of that id to capture).

const list = `document.querySelector(".queue__rows")`;

/** The nth child of the list made to look pointed at: inline styles, which the page's
 *  content security policy lets stand where a style element would be refused. */
const pointed = (child) =>
  `(() => { const row = document.querySelector(".queue__rows").children[${child - 1}]; row.style.background = "var(--wash)"; row.querySelector(".row__actions").style.opacity = "1"; })()`;

/** The service of the player is a real one's, so a missing track can be pasted a link for. */
const service = `(() => { const v = window.__lab.view; window.__lab.view = { ...v, player: { ...v.player, provider: "spotify" } }; })()`;

/** The second track to come offers another recording of itself. */
const offered = `(() => {
  const v = window.__lab.view;
  const upcoming = v.queue.upcoming.map((item, at) => at !== 1 ? item : {
    ...item,
    mine: { ...item.mine, lookup: "offered", other: { title: "Weightless (remastered)", artists: item.track.artists, version: null, duration_ms: item.track.duration_ms } },
  });
  window.__lab.view = { ...v, queue: { ...v.queue, upcoming } };
})()`;

/** The second track to come is taken by its grip and carried 90 pixels down. */
const carried = `(() => {
  HTMLElement.prototype.setPointerCapture = () => {};
  const grip = document.querySelectorAll(".row__grip")[1];
  const row = grip.closest("li").getBoundingClientRect();
  const x = grip.getBoundingClientRect().left + 12;
  const event = (type, y) => new PointerEvent(type, { bubbles: true, clientX: x, clientY: y, button: 0, pointerId: 1 });
  grip.dispatchEvent(event("pointerdown", row.top + 28));
  grip.dispatchEvent(event("pointermove", row.top + 28 + 90));
})()`;

/** The second track to come has a dedication. */
const noted = `(() => {
  const v = window.__lab.view;
  const upcoming = v.queue.upcoming.map((item, at) => (at === 1 ? { ...item, note: "for the drive home" } : item));
  window.__lab.view = { ...v, queue: { ...v.queue, upcoming } };
})()`;

/** The remove button of the second track to come is pressed, and the Pod does not answer. */
const removing = `document.querySelectorAll(".queue__rows > .row")[2].querySelector('button[aria-label^="Remove"]').click()`;

export const EXTRA = {
  "queue-long": { lab: "playing&queue=60", steps: [] },
  "queue-scrolled": { lab: "playing&queue=60", steps: [`${list}.scrollTop = 700`] },
  "queue-end": { lab: "playing&queue=60", steps: [`${list}.scrollTop = ${list}.scrollHeight`] },
  "queue-500": { lab: "playing&queue=500", steps: [] },
  "queue-500-end": { lab: "playing&queue=500", steps: [`${list}.scrollTop = ${list}.scrollHeight`] },
  "queue-pointed": { lab: "playing", steps: [pointed(3)] },
  "queue-offered": { lab: "playing", steps: [offered, pointed(3)] },
  "queue-paste": { lab: "playing", steps: [service, pointed(5)] },
  "queue-form": { lab: "playing", steps: [service, `document.querySelector(".row__word").click()`] },
  "queue-carried": { lab: "playing", steps: [carried] },
  "queue-waiting": { lab: "playing&lag=600000", steps: [removing] },
  "queue-note": { lab: "playing", steps: [noted] },
  "queue-clearing": { lab: "playing", steps: [`document.querySelector(".queue__swap").click()`] },
};
