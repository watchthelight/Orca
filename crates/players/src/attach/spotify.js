// <wtl> project: orca | file: crates/players/src/attach/spotify.js | author: watchthelight </wtl>
//
// Runs inside the page of the Spotify desktop app, through its debugging port. Asks the app's
// own player service to load one track and to hold it paused. The seek comes afterwards,
// through the Windows media controls, where it can be read back.
//
// The service and the shape of its play request are internals of the app, read on Spotify
// 1.3.13 on 2026-12-12 (docs/research/provider-capabilities.md). The request is marked
// "initially paused" on its way down. When it does not have the shape this script knows,
// nothing is sent, so that no track starts out loud, and Orca falls back to the link.
async (id) => {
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

  let player = null;
  const registry = platform.getRegistry();
  const entries = registry && registry._map;
  if (!entries || typeof entries[Symbol.iterator] !== "function") {
    return no("the services of the app have a shape this version of Orca does not know");
  }
  for (const [key, entry] of entries) {
    if (typeof key !== "symbol" || key.description !== "PlayerAPI") continue;
    player = [entry && entry.instance, entry && entry.value, entry].find(
      (candidate) => candidate && typeof candidate.play === "function",
    );
  }
  const inner = player && player._contextPlayer;
  if (!player || !inner || typeof inner.play !== "function") {
    return no("the player service of the app was not found");
  }

  const now = typeof player.getState === "function" ? player.getState() : null;
  if (now && now.item && now.item.type === "ad") return no("an advertisement is playing");

  // Mark the request on its way down, once, and put the app's own function back at once.
  const real = inner.play;
  const own = Object.prototype.hasOwnProperty.call(inner, "play");
  const restore = () => {
    if (own) inner.play = real;
    else delete inner.play;
  };
  let marked = false;
  inner.play = function (request, options) {
    restore();
    const prepared = request && request.preparePlayRequest;
    if (!prepared || typeof prepared !== "object") {
      throw new Error("the play request has a shape this version of Orca does not know");
    }
    prepared.options = prepared.options || {};
    prepared.options.initiallyPaused = true;
    marked = true;
    return real.call(inner, request, options);
  };
  try {
    await player.play({ uri: `spotify:track:${id}` }, { featureIdentifier: "orca" }, {});
  } catch (error) {
    return no(String((error && error.message) || error));
  } finally {
    if (inner.play !== real) restore();
  }
  if (!marked) return no("the play request did not pass through the player service");
  return { ok: true };
}
