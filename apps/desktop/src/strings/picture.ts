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
  failed: (service: string, why: string): string => {
    if (why === "no_picture") return `Your ${service} account has no profile picture.`;
    if (why === "sign_in_again")
      return `Sign in to ${service} again in Settings to use your profile picture.`;
    if (why === "not_signed_in") return `Sign in to ${service} first.`;
    if (why === "player_closed") return `Open ${service} from Orca first.`;
    return `Couldn't get your ${service} picture: ${why}.`;
  },
};
