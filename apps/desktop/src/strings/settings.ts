// <wtl> project: orca | file: apps/desktop/src/strings/settings.ts | author: watchthelight </wtl>
// The settings screen. It lists only what this build can really change or report.

export const settings = {
  title: "Settings",
  back: "Back",
  /** The categories in the sidebar, in their order. */
  panes: {
    profile: "Profile",
    player: "Music player",
    sky: "Sky",
    friends: "Friends",
    privacy: "Privacy",
    updates: "Updates",
    help: "Help & about",
  },
  /** When a change of name or picture is seen, said while it matters. */
  /** Under the name field: when a saved name is seen. */
  nameWhen: "Saved names show in your next Pod.",
  nameWhenInPod: "A saved name shows in this Pod at once.",
  saveName: "Save",
  nameNotInPod: (reason: string): string =>
    `Saved on this computer, but this Pod didn't take it (${reason}). It shows in your next Pod.`,
  pictureNow: "A new picture shows in this Pod at once.",
  signInTitle: "Sign-in",
  skyBoth: "Enter both latitude and longitude, or clear both.",
  skyRange: "Latitude is -90 to 90 and longitude -180 to 180, in degrees, like 40.7 and -74.",
  skyKept: (lat: string, lon: string): string => `Saved: ${lat}, ${lon}.`,
  skyCleared: "Place cleared. The sky shows Sunrise until a place is set.",
  notSaved: (reason: string): string => `Not saved (${reason}). Try again.`,
  readFailed: "Couldn't read this setting.",
  retry: "Retry",
  // Discord. The line says all that Discord is given, so the yes is made knowing it.
  discordName: "Show Orca in my Discord status",
  discordLine:
    "Orca asks Discord to show its icon and \"In a Pod, 3 of 8\" while you're in one. Only the number of people is shown, never a track or anyone's name. Nothing goes to Orca's services.",
  discordUnavailable: "This copy of Orca can't show itself in Discord: it was built without Orca's Discord app id.",
  discordShown: "Discord accepted the activity. Your Discord settings control who can see it.",
  discordConnectionFailed: "Orca couldn't connect to Discord to send your activity. Check that you're signed in to the desktop app. Orca will retry.",
  discordRetrying: "Discord has not confirmed the activity. Orca will try again automatically.",
  discordWaiting: "Waiting for the Discord desktop app.",
  introInPod: "The intro opens on the start screen. Leave the Pod to see it.",
  about: "About",
  version: "Version",
  versionOf: (version: string, debug: boolean): string =>
    debug ? `${version}, debug build` : version,
  checkUpdates: "Check for updates",
  desktopShortcut: "Desktop shortcut",
  installOrca: "Install Orca (optional)",
  installedCopy: (version: string): string => `Installed copy ${version}`,
  installedCurrent: "The installed copy is up to date.",
  updateInstalled: "Update the installed copy?",
  updateInstalledLine: (version: string): string =>
    `Orca will verify version ${version} and restart from the updated installation.`,
  updateTo: (version: string): string => `Update to ${version}`,
  uninstall: "Uninstall",
  uninstallOrca: "Uninstall Orca",
  uninstallTitle: "Uninstall Orca?",
  uninstallLine: "Orca will close and remove the installed app and its shortcuts. Your profile and settings will stay on this PC.",
  installingOrca: "Installing Orca",
  removingOrca: "Uninstalling Orca",
  installationFailed: (detail: string): string => `Couldn't install Orca: ${detail}`,
  removalFailed: (detail: string): string => `Couldn't uninstall Orca: ${detail}`,
  autoChecks: "Check for updates automatically",
  autoChecksLine:
    "At startup and once a day, Orca asks its release page on GitHub for a newer version and " +
    "shows a button in the title bar when there is one. Nothing installs until you press it.",
  skyTitle: "Sky",
  skyLiveName: "Follow the sun",
  skyLiveLine:
    "The light behind the window follows the real sun, from daylight through sunset to night. " +
    "It needs a place to know where the sun is.",
  skyUseLocation: "Use my location",
  skyLocating: "Locating\u2026",
  skyFound: "Location set.",
  skyLocateFailed: (reason: string): string =>
    reason === "off"
      ? "Windows location is off, or off for desktop apps. Turn it on in Windows Settings, or enter a place below."
      : "Couldn't read your location. Enter a place below.",
  skyLat: "Latitude",
  skyLon: "Longitude",
  // A consent line: what is kept, where, and that it goes nowhere.
  skyPlaceLine:
    "Your latitude and longitude, from Windows or typed in. They stay on this computer and are " +
    "never sent anywhere. Orca uses them only to place the sun.",
  coverLightName: "Light the window with the cover",
  coverLightLine:
    "While a track plays, its cover is the light behind the window. Turned off, the sky stays " +
    "there while you listen.",
  updateAvailable: (version: string): string => `Version ${version} is available`,
  checkingUpdates: "Checking for updates",
  upToDate: "This is the newest version.",
  updateFound: (version: string): string => `Version ${version} is available.`,
  installUpdate: (version: string): string => `Install version ${version}`,
  installUpdateLine:
    "Downloads the new version from Orca's release page on GitHub, checks its signature, " +
    "then restarts Orca.",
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
  updateCheckFailed: (reason: string): string => `Couldn't check for updates: ${reason}. Try again.`,
  updateFailed: (reason: string): string =>
    `The new version wasn't installed: ${reason}. This version keeps running.`,
  updateEndsPodTitle: "Update now?",
  // Orca closes to update. What that does to the Pod depends on who asks, and the button says it.
  updateEndsPod: "Updating ends the Pod for everyone.",
  updateEndsPodYes: "End Pod and update",
  updateLeavesPod: "Updating takes you out of the Pod. It goes on without you.",
  updateLeavesPodYes: "Leave Pod and update",
  updateEndsPodNo: "Not now",
  updateNotInDebug: "A development build doesn't update itself.",
  runtime: "WebView2",
  runtimeUnknown: "Version unknown",
  protocol: "Protocol",
  protocolOf: (name: string, minor: number): string => `${name}, minor version ${minor}`,
  license: "License",
  /** The license of this version, by the title in the LICENSE file. A test holds the two together. */
  licenseOf: "Orca Source License 1.0",
  licenses: "Licenses",
  showLicenses: "Show licenses",
  licensesMissing:
    "This copy of Orca came without its license file. The licenses are on the release page, beside the program.",
  licensesFailed: (reason: string): string => `Couldn't read the license file (${reason}).`,
  accounts: "Sign-in",
  // Only services with a sign-in stand here. Spotify has none and stands under Music player.
  accountsLine:
    "Sign in to use your TIDAL library. Sign-in opens in your browser, and Orca never sees your password.",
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
    `Couldn't read the sign-in state (${reason}).`,
  matches: "Track matches",
  matchesLine: "Orca saves matches between tracks of different services on this computer.",
  clearMatches: "Clear matches",
  matchesCleared: "Matches cleared.",
  noMatches: "No matches were saved.",
  matchesInPod: "Matches can't be cleared during a Pod. Leave the Pod, then clear them.",
  matchesFailed: (reason: string): string =>
    `Couldn't clear the matches (${reason}). Restart Orca and try again.`,
  unreadable: (reason: string): string => `Couldn't read the build details (${reason}).`,
  badFacts: "the application sent details this screen doesn't understand",
} as const;
