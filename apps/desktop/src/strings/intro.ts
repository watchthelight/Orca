// <wtl> project: orca | file: apps/desktop/src/strings/intro.ts | author: watchthelight </wtl>
// The intro, shown once to everyone who has not seen the intro of this version.

export const intro = {
  label: "Welcome to Orca",
  madeBy: "Made with love, by Bash",
  credit: "Credit:",
  artist: "sobakazmiy",
  artistTitle: "Opens the artist's page in your browser",
  next: "Next",
  back: "Back",
  skip: "Skip",
  start: "Start listening",
  aboutTitle: "Listen together",
  aboutLines: [
    "Orca plays the same music for two people at the same moment, each on their own Spotify or TIDAL.",
    "Start a Pod and send the invitation, or join a Pod with one you got.",
    "No audio is sent between you. Each of you hears the music from your own app.",
  ],
  pictureTitle: "Your picture",
  pictureLine:
    "Use the profile picture of your music account in Orca. The person in your Pod sees it next to your name.",
  pictureNone: "Keep my color",
  pictureFrom: (service: string): string => `Use my ${service} picture`,
  pictureSignIn: (service: string): string => `Sign in to ${service}`,
  pictureLater: "You can change this in Settings at any time.",
  privacyTitle: "Your privacy",
  privacyLines: [
    "Orca keeps almost everything on this computer. It has no account and shows no ads.",
    "Something leaves your computer only when you do something that needs it, like starting a Pod or searching.",
  ],
  usageChoice: "Send usage counts to help improve Orca",
  usageNote: "Off unless you switch it on. No name, no account, no id. You can change it in Settings.",
  agreeBefore: "By using Orca you agree to the ",
  agreeTerms: "terms of use",
  agreeMiddle: ". The ",
  agreePrivacy: "privacy policy",
  agreeAfter: " says what happens to your data.",
};
