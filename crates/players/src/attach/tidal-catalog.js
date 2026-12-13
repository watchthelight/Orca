// <wtl> project: orca | file: crates/players/src/attach/tidal-catalog.js | author: watchthelight </wtl>
//
// Runs inside the page of the TIDAL desktop app, through its debugging port. Asks the app's own
// catalog for tracks: a text search, or one track by its id. It does what typing in the app's
// search field does, without showing anything: the search text, the list of recent searches and
// the page on show stay as they are (measured on TIDAL 2.48.0 on 2026-12-13).
//
// The store and its action names are internals of the app
// (docs/research/provider-capabilities.md). Every step checks what it relies on and gives up
// with a reason. TIDAL's search does not find a track by its ISRC, so there is no such question
// here: the rows carry the ISRC and the caller compares.
async (op, text, limit) => {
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
  if (!first.content || !first.content.mediaItems || !first.search) {
    return no("the store of the app has a shape this version of Orca does not know");
  }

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

  const row = (id) => {
    const held = state().content.mediaItems[id];
    const item = held && held.item;
    if (!item || (held.type && held.type !== "track")) return null;
    if (item.allowStreaming === false || item.streamReady === false) return null;
    const album = item.album || {};
    return {
      id: String(item.id),
      title: String(item.title),
      version: typeof item.version === "string" ? item.version : null,
      artists: (Array.isArray(item.artists) ? item.artists : []).map((artist) => String(artist.name)),
      album: typeof album.title === "string" ? album.title : null,
      albumId: album.id === undefined || album.id === null ? null : String(album.id),
      durationMs: Math.round(Number(item.duration) * 1000),
      isrc: typeof item.isrc === "string" ? item.isrc : null,
      explicit: typeof item.explicit === "boolean" ? item.explicit : null,
      year: typeof album.releaseDate === "string" ? album.releaseDate.slice(0, 4) : null,
      cover: typeof album.cover === "string" ? album.cover : null,
    };
  };

  if (op === "id") {
    const known = () => Boolean(state().content.mediaItems[text]);
    if (!known()) {
      store.dispatch({
        type: "content/LOAD_SINGLE_MEDIA_ITEM",
        payload: { id: text, itemType: "track" },
      });
      if (!(await until(known, 5000))) return no("TIDAL did not answer for this id");
    }
    const one = row(text);
    return { ok: true, tracks: one === null ? [] : [one] };
  }

  if (op === "search") {
    const hits = () => {
      const lists = state().content.trackLists || {};
      for (const key of Object.keys(lists)) {
        const list = lists[key];
        if (!list || list.entityType !== "search" || list.entityId !== text) continue;
        if (list.dataApiPath !== "search/tracks") continue;
        const sorted = list.sorted && list.sorted.defaultSort;
        return sorted && Array.isArray(sorted.items) ? sorted.items : null;
      }
      return null;
    };
    const answered = () => state().search.queryIdByQueryMap[text] !== undefined && hits() !== null;
    store.dispatch({
      type: "search/SEARCH_FOR",
      payload: { query: text, limit, types: ["TRACKS"] },
    });
    if (!(await until(answered, 6000))) return no("TIDAL did not answer the search");
    const tracks = [];
    for (const id of hits()) {
      const one = row(id);
      if (one !== null) tracks.push(one);
      if (tracks.length >= limit) break;
    }
    return { ok: true, tracks };
  }

  return no("a question this script does not know");
}
