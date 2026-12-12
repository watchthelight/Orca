// <wtl> project: orca | file: apps/desktop/src/strings/settings.ts | author: watchthelight </wtl>
// The settings screen. It lists only what this build can really change or report.

export const settings = {
  title: "Settings",
  back: "Back",
  about: "About",
  version: "Version",
  versionOf: (version: string, debug: boolean): string =>
    debug ? `${version}, debug build` : version,
  runtime: "WebView2",
  runtimeUnknown: "Version not readable",
  protocol: "Protocol",
  protocolOf: (name: string, minor: number): string => `${name}, minor version ${minor}`,
  matches: "Track matches",
  matchesLine:
    "Orca keeps which track on Spotify is which track on TIDAL, so each is looked up once. " +
    "The list stays on this computer.",
  clearMatches: "Clear matches",
  matchesCleared: "Matches cleared.",
  noMatches: "No matches were kept.",
  matchesInPod: "Matches cannot be cleared during a Pod. Leave the Pod, then clear them.",
  matchesFailed: (reason: string): string =>
    `The matches could not be cleared (${reason}). Close Orca, open it again and clear them.`,
  unreadable: (reason: string): string => `The build details could not be read (${reason}).`,
  badFacts: "the application sent details this screen does not understand",
} as const;
