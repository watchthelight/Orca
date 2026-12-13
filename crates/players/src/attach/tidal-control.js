// <wtl> project: orca | file: crates/players/src/attach/tidal-control.js | author: watchthelight </wtl>
//
// Runs inside the page of the TIDAL desktop app, through its debugging port. Does what the
// app's own play button, seek bar and volume slider do: one action to the app's store
// (docs/decisions/0011-the-players-own-controls.md). It reads the app's volume and nothing
// else.
//
// The store and its action names are internals of the app, read on TIDAL 2.48.0 on 2026-12-13.
// Every step checks what it relies on and gives up with a reason, and Orca then uses the
// Windows media controls and the Windows mixer, as it did before.
async (op, value) => {
  const no = (why) => ({ ok: false, why });
  try {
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
    const controls = () => store.getState().playbackControls;
    const first = store.getState();
    if (!first.playQueue || !first.playbackControls) {
      return no("the store of the app has a shape this version of Orca does not know");
    }
    if (first.playQueue.type !== "local") return no("TIDAL plays on another device");
    const level = () => {
      const volume = Number(controls().volume);
      return Number.isFinite(volume) ? Math.min(1, Math.max(0, volume / 100)) : null;
    };

    if (op === "level") {
      const now = level();
      return now === null ? no("the app names no volume") : { ok: true, level: now };
    }
    if (op === "volume") {
      if (level() === null) return no("the app names no volume");
      store.dispatch({ type: "playbackControls/SET_VOLUME", payload: { volume: Math.round(value * 100) } });
      return { ok: true, level: level() };
    }
    if (!controls().mediaProduct) return no("TIDAL holds no track");
    if (op === "play") {
      store.dispatch({ type: "playbackControls/PLAY" });
      return { ok: true };
    }
    if (op === "pause") {
      store.dispatch({ type: "playbackControls/PAUSE" });
      return { ok: true };
    }
    if (op === "seek") {
      store.dispatch({ type: "playbackControls/SEEK", payload: value / 1000 });
      // A position given while paused is kept for whatever plays next (tidal.js).
      if (controls().playbackState !== "PLAYING") window.__orcaSeekKept = true;
      return { ok: true };
    }
    return no("an unknown request");
  } catch (error) {
    // The app changed under the script, or the action threw: this press goes the Windows way.
    return no(String((error && error.message) || error));
  }
}
