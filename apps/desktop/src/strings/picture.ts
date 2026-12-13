// <wtl> project: orca | file: apps/desktop/src/strings/picture.ts | author: watchthelight </wtl>
// The choice of picture: a music account's profile picture, or the listener's color.

export const picture = {
  title: "Your picture",
  line: "The person in your Pod sees it next to your name.",
  usingColor: "Your color stands for you.",
  usingPicture: "Your picture stands for you.",
  usingFrom: (service: string): string => `Your ${service} picture stands for you.`,
  useFrom: (service: string): string => `Use my ${service} picture`,
  useColor: "Use my color instead",
  fetching: "Getting the picture",
  signInFirst: "Sign in to a music service to use its profile picture.",
  signIn: (service: string): string => `Sign in to ${service}`,
  failed: (service: string, why: string): string => {
    if (why === "no_picture") return `Your ${service} account has no profile picture.`;
    if (why === "sign_in_again")
      return `Sign in to ${service} again in Settings, so Orca may read your profile picture.`;
    if (why === "not_signed_in") return `Sign in to ${service} first.`;
    if (why === "player_closed") return `Open ${service} from Orca first: Orca reads the picture from the app.`;
    return `The ${service} picture could not be fetched: ${why}.`;
  },
};
