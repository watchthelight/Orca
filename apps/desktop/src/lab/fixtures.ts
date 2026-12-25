// <wtl> project: orca | file: apps/desktop/src/lab/fixtures.ts | author: watchthelight </wtl>
// Made-up data for the design laboratory. None of it is measured, and none of it is in a built
// page.
import type { BuildFacts } from "../lib/info";
import type { PlayerStatus } from "../lib/players";

export const connected: PlayerStatus[] = [
  { player: "spotify", presence: "connected" },
  { player: "tidal", presence: "connected" },
  { player: "youtube_music", presence: "not_running" },
  { player: "qobuz", presence: "not_running" },
  { player: "apple_music", presence: "not_running" },
  { player: "soundcloud", presence: "not_running" },
];

export const build: BuildFacts = {
  name: "Orca",
  version: "3.1.53",
  debug_build: true,
  protocol: "orca/pod/1",
  protocol_minor: 0,
  webview: null,
};
