// <wtl> project: orca | file: apps/desktop/src/strings/settings.ts | author: watchthelight </wtl>
// The settings screen. It lists only what this build can really change or report.

export const settings = {
  title: "Settings",
  back: "Back",
  about: "About",
  version: "Version",
  versionOf: (version: string, debug: boolean): string =>
    debug ? `${version}, debug build` : version,
  checkUpdates: "Check for updates",
  autoChecks: "Check for updates automatically",
  autoChecksLine:
    "When Orca starts and once a day, it asks its release page on GitHub whether there is a " +
    "newer version, and shows a button in the title bar when there is. Nothing is installed " +
    "until you press it.",
  skyTitle: "Sky",
  skyLiveName: "Follow the sun",
  skyLiveLine:
    "The warm light behind the window tracks the real sun: bright through the day, hard orange " +
    "and red near the horizon, and deep blue at night. It needs the place below to put the sun.",
  skyUseLocation: "Use my location",
  skyLocating: "Finding you\u2026",
  skyFound: "Found your place.",
  skyLocateFailed: "Could not read the location. Turn on Windows location, or set a place by hand.",
  skyLat: "Latitude",
  skyLon: "Longitude",
  skyPlaceLine:
    "Your latitude and longitude, from Windows or by hand. They stay on this computer and are " +
    "never sent anywhere; Orca uses them only to place the sun.",
  updateAvailable: (version: string): string => `Version ${version} is available`,
  checkingUpdates: "Checking for updates",
  upToDate: "This is the newest version.",
  updateFound: (version: string): string => `Version ${version} is available.`,
  installUpdate: (version: string): string => `Install version ${version}`,
  installUpdateLine:
    "Orca downloads the new version from its release page on GitHub, checks its signature, " +
    "replaces this program and starts again.",
  installingUpdate: (version: string): string => `Installing version ${version}`,
  updateStep: {
    downloading: "Downloading",
    verifying: "Checking the signature",
    installing: "Installing",
    restarting: "Starting the new version",
  },
  updateBytes: (received: number, total: number | null): string => {
    const mb = (bytes: number): string => (bytes / 1048576).toFixed(1);
    return total === null ? `(${mb(received)} MB)` : `(${mb(received)} of ${mb(total)} MB)`;
  },
  updateProgress: "Update progress",
  updateCheckFailed: (reason: string): string => `The check failed: ${reason}. Try again.`,
  updateFailed: (reason: string): string =>
    `The new version was not installed: ${reason}. This version keeps running.`,
  updateEndsPodTitle: "Update now?",
  updateEndsPod: "Updating will end the current Pod. Are you sure?",
  updateEndsPodYes: "End the Pod and update",
  updateEndsPodNo: "Not now",
  updateNotInDebug: "A development build does not replace itself.",
  runtime: "WebView2",
  runtimeUnknown: "Version not readable",
  protocol: "Protocol",
  protocolOf: (name: string, minor: number): string => `${name}, minor version ${minor}`,
  license: "License",
  licenseOf: "PolyForm Noncommercial 1.0.0",
  licenses: "Licenses",
  showLicenses: "Show licenses",
  licensesMissing:
    "This copy of Orca came without its license file. The licenses are on the release page, beside the program.",
  licensesFailed: (reason: string): string => `The license file could not be read (${reason}).`,
  accounts: "Sign-in",
  accountsLine:
    "Spotify needs no sign-in: Orca asks the Spotify app it started. Sign in to TIDAL so Orca " +
    "can reach your TIDAL library. The sign-in happens in your browser, and Orca does not see your password.",
  throughApp: "Through the Spotify app, no sign-in needed",
  openTheApp: "Open Spotify from Orca to use your library",
  openApp: (service: string) => `Open ${service}`,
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
