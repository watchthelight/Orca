// <wtl> project: orca | file: scripts/ab/extra/add.mjs | author: watchthelight </wtl>
// The add panel with the listener's library in it, in 2.5.6's laboratory: this side's service is
// Spotify (`reach=spotify`, so the panel calls the library's commands), and the calls are
// answered from made-up data (apps/desktop/fixtures/library.json, the same file the native
// laboratory reads in crates/interface/src/lab/library.rs). No player and no service is asked.
// Each name is the name of a native laboratory state of the same view.
import { readFileSync } from "node:fs";

const data = JSON.parse(readFileSync(new URL("../../../apps/desktop/fixtures/library.json", import.meta.url), "utf8"));

/**
 * The page-side stub. reference.mjs lays `stub`'s function over `__TAURI_INTERNALS__.invoke`, but
 * Tauri 2 defines `invoke` as a property that cannot be written, so that does not take. The
 * commands go by `fetch` to the ipc address (tauri/scripts/ipc-protocol.js), and this source
 * puts the answers there instead: it is evaluated before the page loads, wraps `window.fetch`,
 * and gives reference.mjs a function that answers nothing, so every other call goes through.
 * A like is refused (an error answer) when `refuse` is set.
 */
const stub = (refuse) => `(() => {
  const data = ${JSON.stringify(data)};
  const hit = (id) => {
    const t = data.tracks[id];
    return { track: { isrc: null, title: t.title, artists: t.artists, album: null, version: null,
      duration_ms: t.duration_ms, explicit: null, year: null, refs: [{ provider: "spotify", id }] }, artwork: null };
  };
  const shelf = (id) => [...data.playlists.items, ...data.albums.items, ...data.albums_more.items].find((s) => s.id === id);
  const answer = (command, args) => {
    switch (command) {
      case "library_state": return { ok: { signed_in: true, sign_in_again: false, through_player: true } };
      case "library_playlists": return { ok: data.playlists };
      case "library_albums": return { ok: args.from ? data.albums_more : data.albums };
      case "library_tracks":
        return { ok: { items: (data.shelf_tracks[args.kind + ":" + args.id] ?? []).map(hit), next: null } };
      case "library_find": {
        const found = data.find[String(args.query).trim().toLowerCase()];
        return { ok: found
          ? { tracks: found.tracks.map(hit), albums: found.albums.map(shelf), artists: found.artists }
          : { tracks: [], albums: [], artists: [] } };
      }
      case "library_artist": {
        const page = data.artist[args.id];
        return { ok: { artist: page.artist, top: page.top.map(hit), albums: page.albums.map(shelf) } };
      }
      case "library_liked": return { ok: args.ids.map((id) => data.liked.includes(id)) };
      case "library_like": return ${refuse ? '{ err: { kind: "refused" } }' : "{ ok: null }"};
      case "library_add": return { ok: null };
    }
    return undefined;
  };
  const real = window.fetch.bind(window);
  window.fetch = (input, init) => {
    const url = typeof input === "string" ? input : (input && input.url) || String(input);
    const named = /^(?:https?:\\/\\/ipc\\.localhost|ipc:\\/\\/localhost)\\/([^/?#]+)/.exec(url);
    if (named) {
      let args = {};
      try { args = JSON.parse((init && init.body) || "{}"); } catch { args = {}; }
      const made = answer(named[1], args);
      if (made !== undefined) {
        const failed = made.err !== undefined;
        return Promise.resolve(new Response(JSON.stringify(failed ? made.err : made.ok), {
          status: 200,
          headers: { "Content-Type": "application/json", "Tauri-Response": failed ? "error" : "ok" },
        }));
      }
    }
    return real(input, init);
  };
  return () => undefined;
})()`;

const lab = "add&reach=spotify";
const library = `[...document.querySelectorAll('[role="tab"]')].find((b) => b.textContent.trim() === "Your library")?.click()`;
const opens = (id) => `document.querySelector('[data-opens="${id}"]')?.click()`;
const type = (text) =>
  `(() => { const f = document.querySelector(".add__field"); f.value = ${JSON.stringify(text)}; f.dispatchEvent(new Event("input", { bubbles: true })); })()`;
/** Presses the heart of the second result. */
const heart = `document.querySelectorAll(".hit__heart")[1]?.click()`;
/** Holds the chip where it stands 600 ms into its moment (in, and held), for the picture. */
const hold = `setTimeout(() => document.getAnimations().forEach((a) => { if ((a.effect?.getTiming().duration ?? 0) > 1000) { a.pause(); a.currentTime = 600; } }), 120)`;

export const EXTRA = {
  "add-library": { lab, steps: [library], stub: stub(false) },
  "add-liked": { lab, steps: [library, opens("liked:")], stub: stub(false) },
  "add-playlist": { lab, steps: [library, opens("playlist:p1")], stub: stub(false) },
  "add-artist": { lab, steps: [type("blue"), opens("artist:ar1")], stub: stub(false) },
  "add-found": { lab, steps: [type("blue")], stub: stub(false) },
  "add-menu": {
    lab,
    steps: [type("blue"), `document.querySelectorAll('.hit button[aria-haspopup]')[1]?.click()`],
    stub: stub(false),
  },
  "add-chip": { lab, steps: [type("blue"), `${heart}; ${hold}`], stub: stub(false) },
  "add-said": { lab, steps: [type("blue"), heart], stub: stub(true) },
};
