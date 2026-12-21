// <wtl> project: orca | file: apps/desktop/src/strings/home.ts | author: watchthelight </wtl>
// The home screen: two actions and the way to the settings.

export const home = {
  create: "Create a Pod",
  join: "Join a Pod",
  settings: "Settings",
  running: (version: string): string => `Running ${version}`,
} as const;
