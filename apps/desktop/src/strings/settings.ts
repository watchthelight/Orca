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
  license: "License",
  licenseOf: "MIT",
  licenses: "Licenses",
  showLicenses: "Show licenses",
  licensesMissing:
    "This copy of Orca came without its license file. The file is on the release page, beside the installer.",
  licensesFailed: (reason: string): string => `The license file could not be read (${reason}).`,
  accounts: "Sign-in",
  accountsLine:
    "Sign in to your music service so Orca can search it and find the tracks your friend adds. " +
    "The sign-in happens in your browser. Orca does not see your password.",
  signIn: "Sign in",
  signOut: "Sign out",
  cancelSignIn: "Cancel",
  signedIn: "Signed in",
  notSignedIn: "Not signed in",
  waitingForBrowser: "Waiting for the browser",
  noSignIn: "Not in this build",
  noSignInWhy: (service: string): string =>
    `This build has no sign-in for ${service}. It was built without the service's client id.`,
  signInBusy: "Another sign-in is waiting for the browser. Finish it or cancel it first.",
  signInFailed: (service: string, detail: string): string =>
    `Sign-in to ${service} failed (${detail}). Try again.`,
  signOutFailed: (service: string, detail: string): string =>
    `Sign-out from ${service} failed (${detail}). Try again.`,
  accountsUnreadable: (reason: string): string =>
    `The sign-in state could not be read (${reason}).`,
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
