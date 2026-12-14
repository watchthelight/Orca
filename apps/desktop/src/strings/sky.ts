// <wtl> project: orca | file: apps/desktop/src/strings/sky.ts | author: watchthelight </wtl>
// The words of the sun dial in the title bar (chrome/Sundial.svelte).

export const sky = {
  /** The button, and the panel it opens into. */
  dial: "Sky",
  close: "Close",
  /** In place of the kind of light, while a cover is the light behind the window and the sky
   * does not show: why the sun cannot be turned. */
  covered: "Behind the cover",
  /** Takes the cover away as the light, so the sky shows while a track plays. */
  show: "Show the sky",
  /** The switch in the corner of the panel: the cover of the track that plays lights the window. */
  coverLight: "Light the window with the cover",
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
  /** In place of the kind of light, while the light is the one Orca starts with. */
  rest: "Sunrise",
  /** Gives a sun that was moved by hand back: to the real sun, or to the light Orca starts with. */
  follow: "Follow the sun",
  sunrise: "Back to Sunrise",
} as const;
