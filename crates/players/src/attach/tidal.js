// <wtl> project: orca | file: crates/players/src/attach/tidal.js | author: watchthelight </wtl>
//
// Runs inside the page of the TIDAL desktop app, through its debugging port. Loads one track,
// paused, and moves to a position. It does what the play button of a track row does, without
// starting the sound: the app's own store gets a play queue of that one track.
//
// The store and its action names are internals of the app, read on TIDAL 2.48.0 on 2026-12-12
// (docs/research/provider-capabilities.md). Every step checks what it relies on and gives up
// with a reason, and Orca then falls back to the link.
async (id, startMs) => {
  const no = (why) => ({ ok: false, why });
  const containers = [document.getElementById("wimp"), ...document.body.children].filter(Boolean);
  let store = null;
  let walked = 0;
  for (const node of containers) {
    const key = Object.keys(node).find((name) => name.startsWith("__reactContainer$"));
    if (key === undefined) continue;
    const stack = [node[key]];
    while (stack.length > 0 && store === null && walked < 5000) {
      const fiber = stack.pop();
      walked += 1;
      if (!fiber) continue;
      const held = fiber.memoizedProps && fiber.memoizedProps.store;
      if (held && typeof held.dispatch === "function" && typeof held.getState === "function") {
        store = held;
        break;
      }
      if (fiber.sibling) stack.push(fiber.sibling);
      if (fiber.child) stack.push(fiber.child);
    }
    if (store !== null) break;
  }
  if (store === null) return no("the store of the app was not found");
  const state = () => store.getState();
  const first = state();
  if (!first.playQueue || !first.playbackControls || !first.content) {
    return no("the store of the app has a shape this version of Orca does not know");
  }
  if (first.playQueue.type !== "local") return no("TIDAL plays on another device");

  // Store notifications come at once, also while the window is hidden. Timers do not.
  const until = (test, ms) =>
    new Promise((resolve) => {
      if (test()) {
        resolve(true);
        return;
      }
      const timer = setTimeout(() => {
        off();
        resolve(false);
      }, ms);
      const off = store.subscribe(() => {
        if (!test()) return;
        clearTimeout(timer);
        off();
        resolve(true);
      });
    });

  const known = () => {
    const items = state().content.mediaItems;
    return Boolean(items && items[id] && items[id].item);
  };
  if (!known()) {
    store.dispatch({ type: "content/LOAD_SINGLE_MEDIA_ITEM", payload: { id, itemType: "track" } });
    if (!(await until(known, 5000))) return no("TIDAL has no track with this id for this account");
  }

  const uid = `pq__orca__${Date.now().toString(16)}`;
  store.dispatch({
    type: "playQueue/RESET",
    payload: {
      currentIndex: 0,
      elements: [
        { context: { type: "UNKNOWN" }, mediaItemId: Number(id), priority: "priority_none", uid },
      ],
    },
  });
  const loaded = () => {
    const controls = state().playbackControls;
    const product = controls.mediaProduct;
    return Boolean(product) && String(product.productId) === id && !controls.prefilled;
  };
  if (!(await until(loaded, 6000))) return no("TIDAL did not load the track");
  // TIDAL keeps a position it was given while paused and goes there when it next plays,
  // whatever track that is by then. Measured on 2026-12-13: a track loaded at 50 s and never
  // played, then another loaded at 0, began at 50 s. So the start of a track is given too,
  // when a position may still be kept: after a load at a position, and on the first load in
  // this page, when nobody knows. Not every time: a kept position, also 0, makes TIDAL stop
  // for about a tenth of a second as it starts.
  if (startMs > 0 || window.__orcaSeekKept !== false) {
    store.dispatch({ type: "playbackControls/SEEK", payload: startMs / 1000 });
  }
  window.__orcaSeekKept = startMs > 0;

  const item = state().content.mediaItems[id].item;
  return { ok: true, title: String(item.title), durationMs: Math.round(Number(item.duration) * 1000) };
}
