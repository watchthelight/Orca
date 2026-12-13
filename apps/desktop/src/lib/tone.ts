// <wtl> project: orca | file: apps/desktop/src/lib/tone.ts | author: watchthelight </wtl>
// The order in which the window goes from Sunrise to an artwork and back.
//
// Dark text needs a ground of relative luminance 0.38 or more to reach 4.5:1, and the pale text
// of Luminous needs 0.16 or less. A background that moves from one to the other passes through
// that band, and no text color is legible on it there. So the foreground is never drawn while
// the background crosses: it fades out on the old ground, the tone switches while nothing is
// drawn, the backdrop crosses, and the foreground fades in on the new ground. Between two
// artworks the ground stays dark and the pale text stays.

export type Tone = "sunrise" | "luminous";

/** shown: drawn at full strength. out: fading out. crossing: not drawn, the backdrop moves. */
export type TonePhase = "shown" | "out" | "crossing";

/** How long the foreground takes to fade out on the old ground. */
export const OUT_MS = 120;
/** How long the backdrop takes to cross from one ground to the other. */
export const CROSS_MS = 420;
/** How long the foreground takes to fade in on the new ground. */
export const IN_MS = 220;

export interface ToneStep {
  /** Milliseconds after the tone was asked for. */
  at: number;
  phase: TonePhase;
  /** The tone the foreground and the backdrop take from this step on. */
  switches: boolean;
}

/** The steps from one tone to the other. With reduced motion it is one cut. */
export function toneSteps(reducedMotion: boolean): ToneStep[] {
  if (reducedMotion) return [{ at: 0, phase: "shown", switches: true }];
  return [
    { at: 0, phase: "out", switches: false },
    { at: OUT_MS, phase: "crossing", switches: true },
    { at: OUT_MS + CROSS_MS, phase: "shown", switches: false },
  ];
}

/** When the backdrop has stopped moving, counted from the request. */
export const SETTLED_MS = OUT_MS + CROSS_MS;
