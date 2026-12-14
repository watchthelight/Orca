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
  start: "Start listening",
  aboutTitle: "How Orca works",
  aboutLines: [
    "Orca plays the same music for up to three people at the same moment, each on their own Spotify or TIDAL.",
    "Start a Pod and send the invitation, or join a Pod with one you got.",
    "No audio is sent between you. Each of you hears the music from your own app.",
  ],
  pictureTitle: "Your picture",
  pictureLine:
    "Use the profile picture of your music account in Orca. The people in your Pod see it next to your name.",
  pictureNone: "Keep my color",
  pictureFrom: (service: string): string => `Use my ${service} picture`,
  pictureSignIn: (service: string): string => `Sign in to ${service}`,
  pictureLater: "You can change this in Settings at any time.",
  privacyTitle: "Your privacy",
  // The same three things as the short version of the privacy policy, in its order.
  privacyLines: [
    "Orca keeps almost everything on this computer. It has no accounts of its own and shows no ads.",
    "Something leaves your computer when you do something that needs it, like starting a Pod, searching or turning on friends.",
    "The one exception: Orca checks for updates when it starts and once a day. You can turn that off in Settings.",
  ],
  usageChoice: "Send usage counts to help improve Orca",
  usageNote: "Off unless you switch it on. No name, no account, no id. You can change it in Settings.",
  usageNotRead: (detail: string): string => `Orca could not read this choice: ${detail}`,
  usageNotSaved: (detail: string): string => `Orca could not save this choice: ${detail}`,
  agreeBefore: "By using Orca you agree to the ",
  agreeTerms: "terms of use",
  agreeMiddle: ". The ",
  agreePrivacy: "privacy policy",
  agreeAfter: " says what happens to your data.",
};
