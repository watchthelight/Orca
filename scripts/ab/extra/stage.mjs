// <wtl> project: orca | file: scripts/ab/extra/stage.mjs | author: watchthelight </wtl>
// The stage of the Pod in states the laboratory reaches only by changing the Pod it holds
// (`window.__lab`, lab/pod.svelte.ts): a version after the title, a dedication card, a
// crossing between two tracks' names, a reaction that waits. Each name is the name of a native
// laboratory state of the same view.

/** Changes the track that plays through the laboratory's Pod: `body` maps the current item. */
const change = (body) =>
  `(() => { const lab = window.__lab; const v = lab.view; const c = v.queue.current;
     lab.view = { ...v, queue: { ...v.queue, current: (${body})(c) } }; })()`;

/** Presses the first reaction. */
const react = `document.querySelector(".reactions__one")?.click()`;

export const EXTRA = {
  // The Pod answers 4 seconds late (`lag`): the press has waited longer than WAIT_MS, so the
  // reaction is dimmed and `aria-busy`.
  "stage-waiting": { lab: "playing&lag=4000", steps: [react] },
  // A note from the Friend on the track that has just started: it shows for six seconds, so the
  // picture (1500 ms after) has the card sharp.
  "stage-dedication": {
    lab: "playing",
    steps: [
      change(
        `(c) => ({ ...c, id: "dedicated", note: "Play this one loud.", added_by: window.__lab.view.guests[0].id })`,
      ),
    ],
  },
  // The names change to another track's and the crossing is held half way (75 of its 150 ms).
  "stage-crossing": {
    lab: "playing",
    steps: [
      `${change(`(c) => ({ ...c, track: { ...c.track, title: "Blue hour", artists: ["Stillwater"] } })`)};
       setTimeout(() => document.getAnimations().forEach((a) => {
         if (a.effect?.target?.classList?.contains("stage__who")) { a.pause(); a.currentTime = 75; }
       }), 30)`,
    ],
  },
  "stage-long-title": {
    lab: "playing",
    steps: [
      change(
        `(c) => ({ ...c, track: { ...c.track, title: "A distant horizon of long summer evenings", version: "Remastered 2011" } })`,
      ),
    ],
  },
  "stage-version": {
    lab: "playing",
    steps: [change(`(c) => ({ ...c, track: { ...c.track, version: "Live" } })`)],
  },
};
