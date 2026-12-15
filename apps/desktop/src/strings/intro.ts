// <wtl> project: orca | file: apps/desktop/src/strings/intro.ts | author: watchthelight </wtl>
// The intro, shown once to everyone who has not seen the intro of this version.

export const intro = {
  label: "Introduction",
  madeBy: "Made with love, by Bash",
  credit: "Credit:",
  artist: "sobakazmiy",
  artistTitle: "Opens the artist's page in your browser",
  next: "Next",
  back: "Back",
  skip: "Skip",
  start: "Done",
  aboutTitle: "How Orca works",
  aboutLines: [
    "Orca plays the same music for up to eight people at the same moment, each on their own Spotify or TIDAL.",
    "Start a Pod and send the invitation, or join a Pod with one you got.",
    "No audio is sent between you. Each of you hears the music from your own app.",
  ],
  pictureTitle: "Your picture",
  pictureLine:
    "Use the profile picture of your music account in Orca. The people in your Pod see it next to your name.",
  pictureNone: "Keep my color",
  pictureFrom: (service: string): string => `Use my ${service} picture`,
  pictureSignIn: (service: string): string => `Sign in to ${service}`,
  pictureLater: "You can change this in Settings.",
  // The sky that follows the sun. The second line is the consent: what is read, when, where it
  // is kept and that it goes nowhere. Nothing is asked of Windows before the button is pressed.
  skyTitle: "Follow the sun",
  skyLine:
    "The light behind Orca's window can follow the real sun, from daylight through sunset to night. For that, Orca needs to know where you are.",
  skyOn: "On. The sky follows the sun where you are.",
  skyOff: "Turn off",
  // This page has no field for a place: the way on from a failure is Settings, which has one.
  skyFailed: (reason: string): string =>
    reason === "off"
      ? "Windows location is off, or off for desktop apps. Turn it on in Windows Settings and try again, or enter a place in Orca's Settings."
      : "Couldn't read your location. You can enter a place in Settings.",
  skyNote:
    "Windows gives Orca your latitude and longitude once, when you press the button. They stay on this computer and are never sent anywhere. You can change this in Settings.",
  // Friends. The consent is the line Settings shows, whole (strings/friends.ts, settingsLine),
  // so it is read before the yes. Nothing is sent until the yes.
  // The Discord picture. The consent (what Orca gets) is the chooser's own line.
  discordTitle: "Your Discord picture",
  discordLine: "Use your Discord profile picture in Orca, so the people in your Pod see the same face as in Discord.",
  discordSkip: "Not now",
  discordLater: "You can refresh it or sync it again anytime in Settings > Profile.",
  friendsTitle: "Friends",
  friendsNo: "Not now",
  friendsOn: "Friends are on.",
  friendsOff: "Friends are off.",
  friendsNote: "You can change this in Settings, under Friends.",
  friendsUnread: "Couldn't read your friends choice. Choose again, or later in Settings.",
  privacyTitle: "Your privacy",
  // The same three things as the short version of the privacy policy, in its order.
  privacyLines: [
    "Orca keeps almost everything on this computer. It has no accounts of its own and shows no ads.",
    "Orca sends data only for things you start, such as a Pod, a search or Friends.",
    "The one exception: Orca checks for updates when it starts and once a day. You can turn that off in Settings.",
  ],
  usageChoice: "Send usage counts to help improve Orca",
  usageNote: "The counts carry no name, account or id. You can change this in Settings.",
  usageNotRead: (detail: string): string => `Couldn't read this choice: ${detail}`,
  usageNotSaved: (detail: string): string => `Couldn't save this choice: ${detail}`,
  agreeBefore: "By using Orca you agree to the ",
  agreeTerms: "terms of use",
  agreeMiddle: ". The ",
  agreePrivacy: "privacy policy",
  agreeAfter: " says what happens to your data.",
};
