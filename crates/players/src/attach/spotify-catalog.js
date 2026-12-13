// <wtl> project: orca | file: crates/players/src/attach/spotify-catalog.js | author: watchthelight </wtl>
//
// Runs inside the page of the Spotify desktop app, through its debugging port. Asks the app's
// own catalog for tracks: a text search (which also finds a track by `isrc:` and its code), or
// one track by its id. It calls the function the app's search page and track page call, and
// shows nothing: the page on show and the search field stay as they are.
//
// The app names each of its questions by a code that changes with its version. The code is read
// from the app's own script files, the ones the page already runs; `known` carries the codes an
// earlier call found, so the files are read once. The service names are internals of the app,
// read on Spotify 1.3.13 on 2026-12-13 (docs/research/provider-capabilities.md). Every step
// checks what it relies on and gives up with a reason.
async (op, text, limit, known) => {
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
  let ask = null;
  for (const [key, entry] of entries) {
    if (typeof key !== "symbol" || key.description !== "GraphQLLoader") continue;
    ask = [entry && entry.instance, entry && entry.value, entry].find(
      (candidate) => typeof candidate === "function",
    );
  }
  if (typeof ask !== "function") return no("the catalog service of the app was not found");

  // The codes this version of the app uses, from its own script files.
  const codes = Object.assign({}, known && typeof known === "object" ? known : {});
  const read = async (name) => {
    const files = new Set();
    for (const script of document.scripts) if (script.src) files.add(script.src);
    for (const entry of performance.getEntriesByType("resource")) files.add(entry.name);
    for (const file of ["xpui-routes-search.js", "xpui-modules.js", "xpui.js"]) {
      files.add(`${location.origin}/${file}`);
    }
    const own = [...files].filter(
      (file) => file.startsWith(`${location.origin}/`) && file.split("?")[0].endsWith(".js"),
    );
    const near = name.startsWith("search") ? "search" : "xpui";
    own.sort((a, b) => Number(b.includes(near)) - Number(a.includes(near)));
    const shapes = [
      new RegExp(`"${name}","query","([0-9a-f]{64})"`),
      new RegExp(`name:"${name}",operation:"query",sha256Hash:"([0-9a-f]{64})"`),
    ];
    for (const file of own.slice(0, 60)) {
      let source = "";
      try {
        const answer = await fetch(file);
        if (!answer.ok) continue;
        source = await answer.text();
      } catch {
        continue;
      }
      for (const shape of shapes) {
        const hit = source.match(shape);
        if (hit) return hit[1];
      }
    }
    return null;
  };
  const question = async (name, variables) => {
    const tried = new Set();
    for (const code of [codes[name], null]) {
      const sha256Hash = typeof code === "string" ? code : await read(name);
      if (typeof sha256Hash !== "string" || tried.has(sha256Hash)) continue;
      tried.add(sha256Hash);
      try {
        const answer = await ask({ name, operation: "query", sha256Hash, value: null }, variables);
        if (answer && answer.data && !(answer.errors && answer.errors.length > 0)) {
          codes[name] = sha256Hash;
          return answer.data;
        }
      } catch {
        // An old code is refused. The files are read on the next round.
      }
      delete codes[name];
    }
    return null;
  };

  const names = (list) =>
    (list && Array.isArray(list.items) ? list.items : [])
      .map((artist) => artist && artist.profile && artist.profile.name)
      .filter((name) => typeof name === "string");
  const row = (data, artists) => {
    if (!data || data.__typename !== "Track" || typeof data.id !== "string") return null;
    if (data.playability && data.playability.playable === false) return null;
    const album = data.albumOfTrack || {};
    const covers = (album.coverArt && Array.isArray(album.coverArt.sources) ? album.coverArt.sources : [])
      .filter((cover) => cover && typeof cover.url === "string")
      .sort((a, b) => Number(a.width || 0) - Number(b.width || 0));
    const cover = covers.find((one) => Number(one.width || 0) >= 640) || covers[covers.length - 1];
    const rating = data.contentRating && data.contentRating.label;
    return {
      id: data.id,
      title: String(data.name),
      version: null,
      artists,
      album: typeof album.name === "string" ? album.name : null,
      albumId: typeof album.id === "string" ? album.id : null,
      durationMs: Number(data.duration && data.duration.totalMilliseconds),
      isrc: null,
      explicit: typeof rating === "string" ? rating === "EXPLICIT" : null,
      year: album.date && album.date.year ? String(album.date.year) : null,
      cover: cover ? cover.url : null,
    };
  };

  if (op === "id") {
    const data = await question("getTrack", { uri: `spotify:track:${text}` });
    if (data === null) return no("Spotify did not answer for this id");
    const track = data.trackUnion;
    const one = track ? row(track, [...names(track.firstArtist), ...names(track.otherArtists)]) : null;
    return { ok: true, tracks: one === null ? [] : [one], known: codes };
  }

  if (op === "search") {
    const data = await question("searchTracks", {
      searchTerm: text,
      offset: 0,
      limit,
      numberOfTopResults: 5,
      includeAudiobooks: false,
      includePreReleases: false,
    });
    if (data === null) return no("Spotify did not answer the search");
    const found = data.searchV2 && data.searchV2.tracksV2;
    const tracks = [];
    for (const hit of found && Array.isArray(found.items) ? found.items : []) {
      const track = hit && hit.item && hit.item.data;
      const one = track ? row(track, names(track.artists)) : null;
      if (one !== null) tracks.push(one);
      if (tracks.length >= limit) break;
    }
    return { ok: true, tracks, known: codes };
  }

  return no("a question this script does not know");
}
