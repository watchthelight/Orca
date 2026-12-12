// <wtl> project: orca | file: apps/desktop/src/strings/dev.ts | author: watchthelight </wtl>
// The development screen: what the main window shows until the real interface exists.

export const dev = {
  version: (version: string, debug: boolean): string =>
    `Version ${version}${debug ? ", debug build" : ""}. Nothing has been released yet.`,
  versionUnknown: "Development version.",
  whatTitle: "What this build does",
  what:
    "It starts, shows the loading window and then this screen. Pods cannot be created or joined yet: the session engine is not part of this build.",
  errorTitle: "This screen could not read from the application",
  badFacts: "the application sent facts this screen does not understand",
  measuredTitle: "Measured at this start",
  measuredHint:
    "Milliseconds since the program's first line ran, timed by the application itself, in the order things happened.",
  splashDrawn: "Loading window drawn",
  splashSilent: "it did not report",
  mainShown: "Main window shown",
  notYet: "not yet",
  milliseconds: (value: number): string => `${value} ms`,
  buildTitle: "This build",
  runtime: "Interface runtime",
  runtimeVersion: (version: string | null): string =>
    version === null ? "WebView2, version not readable" : `WebView2 ${version}`,
  protocol: "Session protocol",
  protocolVersion: (name: string, minor: number): string => `${name}, minor version ${minor}`,
} as const;
