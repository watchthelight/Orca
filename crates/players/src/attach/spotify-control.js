// <wtl> project: orca | file: crates/players/src/attach/spotify-control.js | author: watchthelight </wtl>
//
// Runs inside the page of the Spotify desktop app, through its debugging port. Does what the
// app's own play button, seek bar and volume slider do, through the app's player and playback
// services (docs/decisions/0011-the-players-own-controls.md). It reads the app's volume and
// whether it is paused, and nothing else.
//
// The services are internals of the app, read on Spotify 1.3.13 on 2026-12-13. Every step
// checks what it relies on and gives up with a reason, and Orca then uses the Windows media
// controls and the Windows mixer, as it did before.
async (op, value) => {
  const no = (why) => ({ ok: false, why });
  const containers = [document.getElementById("main"), ...document.body.children].filter(Boolean);
  let platform = null;
  let walked = 0;
  for (const node of containers) {
    const key = Object.keys(node).find((name) => name.startsWith("__reactContainer$"));
    if (key === undefined) continue;
    const stack = [node[key]];
    while (stack.length > 0 && platform === null && walked < 20000) {
      const fiber = stack.pop();
      walked += 1;
      if (!fiber) continue;
      const props = fiber.memoizedProps;
      if (props && props.platform && typeof props.platform.getRegistry === "function") {
        platform = props.platform;
        break;
      }
      if (fiber.sibling) stack.push(fiber.sibling);
      if (fiber.child) stack.push(fiber.child);
    }
    if (platform !== null) break;
  }
  if (platform === null) return no("the services of the app were not found");
  const registry = platform.getRegistry();
  const entries = registry && registry._map;
  if (!entries || typeof entries[Symbol.iterator] !== "function") {
    return no("the services of the app have a shape this version of Orca does not know");
  }
  const service = (name, method) => {
    for (const [key, entry] of entries) {
      if (typeof key !== "symbol" || key.description !== name) continue;
      const found = [entry && entry.instance, entry && entry.value, entry].find(
        (candidate) => candidate && typeof candidate[method] === "function",
      );
      if (found) return found;
    }
    return null;
  };

  try {
    if (op === "level" || op === "volume") {
      const playback = service("PlaybackAPI", "getVolume");
      if (!playback || typeof playback.setVolume !== "function") {
        return no("the playback service of the app was not found");
      }
      if (op === "volume") await playback.setVolume(value);
      const level = Number(await playback.getVolume());
      if (!Number.isFinite(level)) return no("the app names no volume");
      return { ok: true, level: Math.min(1, Math.max(0, level)) };
    }
    const player = service("PlayerAPI", "getState");
    if (!player) return no("the player service of the app was not found");
    const now = player.getState();
    if (!now || !now.item) return no("Spotify holds no track");
    if (now.item.type === "ad") return no("an advertisement is playing");
    // Spotify refuses a pause while paused and a resume while playing.
    if (op === "play") {
      if (typeof player.resume !== "function") return no("the app has no resume");
      if (now.isPaused) await player.resume();
      return { ok: true };
    }
    if (op === "pause") {
      if (typeof player.pause !== "function") return no("the app has no pause");
      if (!now.isPaused) await player.pause();
      return { ok: true };
    }
    if (op === "seek") {
      if (typeof player.seekTo !== "function") return no("the app has no seek");
      await player.seekTo(value);
      return { ok: true };
    }
  } catch (error) {
    return no(String((error && error.message) || error));
  }
  return no("an unknown request");
}
