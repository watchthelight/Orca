// <wtl> project: orca | file: scripts/ab/extra/stage-heart.mjs | author: watchthelight </wtl>
// The heart beside the artists on the stage (pod/Like.svelte), in 2.5.6's laboratory: the track
// that plays is a track on Spotify (`like=<id>&likeon=spotify`), and the calls are answered from
// made-up data (apps/desktop/fixtures/library.json, the same file the native laboratory reads).
// No player and no service is asked. Each name is the name of a native laboratory state.
import { readFileSync } from "node:fs";

const data = JSON.parse(readFileSync(new URL("../../../apps/desktop/fixtures/library.json", import.meta.url), "utf8"));

/** The stub (see reference.mjs): `closed` has Spotify not open from Orca, so the heart is blocked. */
const stub = (closed) => `(command, args) => {
  const liked = ${JSON.stringify(data.liked)};
  switch (command) {
    case "library_state":
      return ${closed ? "{ signed_in: false, sign_in_again: false, through_player: true }" : "{ signed_in: true, sign_in_again: false, through_player: true }"};
    case "library_liked": return args.ids.map((id) => liked.includes(id));
    case "library_like": return null;
  }
  return undefined;
}`;

export const EXTRA = {
  "stage-heart": { lab: "playing&like=t2&likeon=spotify", stub: stub(false) },
  "stage-liked": { lab: "playing&like=t1&likeon=spotify", stub: stub(false) },
  "stage-heart-off": { lab: "playing&like=t2&likeon=spotify", stub: stub(true) },
};
