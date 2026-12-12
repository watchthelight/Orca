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
  unreadable: (reason: string): string => `The build details could not be read (${reason}).`,
  badFacts: "the application sent details this screen does not understand",
} as const;
