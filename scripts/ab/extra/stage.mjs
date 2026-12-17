// <wtl> project: orca | file: scripts/ab/extra/stage.mjs | author: watchthelight </wtl>
// The stage of the Pod in states the laboratory reaches only by changing the Pod it holds
// (`window.__lab`, lab/pod.svelte.ts): a version after the title, a dedication card, a
// crossing between two tracks' names, a reaction that waits. Each name is the name of a native
// laboratory state of the same view.

/** Changes the track that plays through the laboratory's Pod: `body` maps the current item. */
const change = (body) =>
  `(() => { const lab = window.__lab; const v = lab.view; const c = v.queue.current;
     lab.view = { ...v, queue: { ...v.queue, current: (${body})(c) } }; })()`;

export const EXTRA = {
  "stage-version": {
    lab: "playing",
    steps: [change(`(c) => ({ ...c, track: { ...c.track, version: "Live" } })`)],
  },
};
