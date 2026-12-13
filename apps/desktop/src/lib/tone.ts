// <wtl> project: orca | file: apps/desktop/src/lib/tone.ts | author: watchthelight </wtl>
// The order in which the window goes from Sunrise to an artwork and back.
//
// Dark text needs a ground of relative luminance 0.38 or more to reach 4.5:1, and the pale text
// of Luminous needs 0.16 or less. A background that moves from one to the other passes through
// that band, and no text color is legible on it there. The foreground stays drawn all the same:
// at the first moment the text color and a backing of the new tone's own ground switch
// together, the backing at a strength that keeps the text legible whatever lies under it (about
// 8:1 at worst, either way). The backdrop crosses under the backing, and once it is still the
// backing fades and the backdrop shows. Between two artworks the ground stays dark and the
// pale text stays.

export type Tone = "sunrise" | "luminous";

/** shown: the backdrop shows through. backed: the new tone's ground lies under the foreground. */
export type TonePhase = "shown" | "backed";

/** How long the backdrop takes to cross from one ground to the other. */
export const CROSS_MS = 420;
/** How long the backing takes to fade once the backdrop is still. */
export const IN_MS = 220;
/** How strong the backing is while the backdrop crosses. */
export const BACKING = 0.9;

export interface ToneStep {
  /** Milliseconds after the tone was asked for. */
  at: number;
  phase: TonePhase;
  /** The tone the foreground, the backing and the backdrop take from this step on. */
  switches: boolean;
}

/** The steps from one tone to the other. With reduced motion it is one cut. */
export function toneSteps(reducedMotion: boolean): ToneStep[] {
  if (reducedMotion) return [{ at: 0, phase: "shown", switches: true }];
  return [
    { at: 0, phase: "backed", switches: true },
    { at: CROSS_MS, phase: "shown", switches: false },
  ];
}

/** When the backdrop has stopped moving, counted from the request. */
export const SETTLED_MS = CROSS_MS;