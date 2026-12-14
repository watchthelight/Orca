// <wtl> project: orca | file: apps/desktop/src/strings/sky.ts | author: watchthelight </wtl>
// The words of the sun dial in the title bar (chrome/Sundial.svelte).

export const sky = {
  /** The button, and the panel it opens into. */
  dial: "Sky",
  close: "Close",
  /** Why the button does nothing while a cover is the light behind the window. */
  covered: "The cover lights the window while a track plays.",
  /** The sun on the ring, to a screen reader: a slider over the day. */
  sun: "Time of day",
  phase: {
    day: "Day",
    golden: "Golden hour",
    dawn: "Dawn",
    dusk: "Dusk",
    twilight: "Twilight",
    night: "Night",
  },
  /** Gives a sun that was moved by hand back: to the real sun, or to the light Orca starts with. */
  follow: "Follow the sun",
  sunrise: "Back to Sunrise",
} as const;
