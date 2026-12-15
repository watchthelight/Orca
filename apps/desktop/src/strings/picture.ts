// <wtl> project: orca | file: apps/desktop/src/strings/picture.ts | author: watchthelight </wtl>
// The choice of picture: a music account's profile picture, or the listener's color.

export const picture = {
  title: "Your picture",
  line: "The people in your Pod see it next to your name.",
  usingColor: "Using your color.",
  usingPicture: "Using your picture.",
  usingFrom: (service: string): string => `Using your ${service} picture.`,
  useFrom: (service: string): string => `Use my ${service} picture`,
  useColor: "Use my color instead",
  fetching: "Getting the picture",
  signInFirst: "Sign in to a music service to use its profile picture.",
  signIn: (service: string): string => `Sign in to ${service}`,
  /** On a sign-in button that cannot work in this build, and under the buttons. */
  notInBuild: (service: string): string =>
    `This build has no sign-in for ${service}. It was built without the service's client id.`,
  // Discord: what Orca gets is said before the sign-in, and when a refresh is kept.
  discordUse: "Use my Discord picture",
  discordConnect: "Connect Discord",
  discordRefresh: "Refresh",
  discordSignOut: "Sign out of Discord",
  discordWhat:
    "Connecting opens Discord in your browser. Orca asks only to see who you are: your user id, name and picture. It keeps the picture and nothing else.",
  discordWaiting: "Waiting for your browser\u2026",
  discordAgain: "Refresh takes your Discord picture again, after you change it in Discord.",
  discordKept: "Your last Discord picture stays until you choose another.",
  discordRefreshed: "Picture refreshed.",
  failed: (service: string, why: string): string => {
    if (why === "no_picture") return `Your ${service} account has no profile picture.`;
    if (why === "sign_in_again")
      return `Sign in to ${service} again in Settings to use your profile picture.`;
    if (why === "not_signed_in") return `Sign in to ${service} first.`;
    if (why === "player_closed") return `Open ${service} from Orca first.`;
    if (why === "cancelled") return `The ${service} sign-in was cancelled.`;
    if (why === "busy") return "Another sign-in is waiting for your browser. Finish or cancel it first.";
    if (why.startsWith("network")) return `Couldn't reach ${service}. Your picture stays as it was. Try again later.`;
    return `Couldn't get your ${service} picture: ${why}.`;
  },
};
