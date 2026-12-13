// <wtl> project: orca | file: apps/desktop/src/lib/environment.ts | author: watchthelight </wtl>
// Which of the two environments the window is in: Sunrise, or the artwork of the recording
// that plays (docs/design/environment-state-machine.md).
//
// The artwork is prepared in whichever of two buffers is not on screen and shown only once it
// is decoded. A request carries the name of its recording, and an answer for any other
// recording than the one wanted now is dropped, so a slow answer for an earlier track can
// never cover a later one. A pause changes nothing here.

export type Phase =
  /** Nothing has begun playing. */
  | "sunrise"
  /** Playback began and the artwork is being prepared. Sunrise is still what shows. */
  | "to_luminous"
  /** The artwork of the recording that plays is the environment. */
  | "luminous"
  /** The next recording began. The old artwork shows while the new one is prepared. */
  | "track_transition"
  /** Playback was cleared, or no artwork could be had. The artwork fades out. */
  | "to_sunrise";

export interface Buffer {
  /** The recording this artwork belongs to. */
  key: string;
  /** An address the page can draw: a blob or a file of its own. */
  url: string;
  /** How far the blurred copy is darkened so pale text stays readable on it, 0 to 1. */
  brightness: number;
  /** How far its colors are strengthened (lib/art.ts). Left out: the usual 1.15. */
  saturation?: number;
}

export interface Environment {
  phase: Phase;
  /** The recording whose artwork is wanted, or null. */
  wanted: string | null;
  buffers: readonly [Buffer | null, Buffer | null];
  /** The buffer that is on screen while an artwork shows. */
  front: 0 | 1;
}

export type EnvironmentEvent =
  /** The player confirmed that this recording plays. */
  | { type: "began"; key: string }
  /** The artwork of a recording is decoded and ready to be shown. */
  | { type: "artwork"; key: string; url: string; brightness: number; saturation?: number }
  /** No artwork could be had for a recording within the time allowed. */
  | { type: "no_artwork"; key: string }
  /** Nothing plays any more: the queue ran out or the Pod is over. */
  | { type: "cleared" }
  /** The fade back to Sunrise has finished. */
  | { type: "faded" };

export const sunrise: Environment = {
  phase: "sunrise",
  wanted: null,
  buffers: [null, null],
  front: 0,
};

/** Whether an artwork is what shows, so the foreground has to be the pale one. */
export function showsArtwork(environment: Environment): boolean {
  return environment.phase === "luminous" || environment.phase === "track_transition";
}

/** The artwork on screen, or null in Sunrise. */
export function shown(environment: Environment): Buffer | null {
  return showsArtwork(environment) ? environment.buffers[environment.front] : null;
}

export function step(now: Environment, event: EnvironmentEvent): Environment {
  switch (event.type) {
    case "began": {
      if (event.key === now.wanted) return now;
      const showing = shown(now);
      if (showing !== null && showing.key === event.key) {
        return { ...now, phase: "luminous", wanted: event.key };
      }
      const phase = showing !== null ? "track_transition" : "to_luminous";
      return { ...now, phase, wanted: event.key };
    }
    case "artwork": {
      // An answer for a recording that is no longer wanted. Whatever shows now stays.
      if (event.key !== now.wanted) return now;
      if (now.phase !== "to_luminous" && now.phase !== "track_transition") return now;
      // The buffer that is not on screen, or not fading off it.
      const back = now.buffers[now.front] !== null ? ((1 - now.front) as 0 | 1) : now.front;
      const buffer: Buffer = { key: event.key, url: event.url, brightness: event.brightness };
      if (event.saturation !== undefined) buffer.saturation = event.saturation;
      const buffers: [Buffer | null, Buffer | null] = [now.buffers[0], now.buffers[1]];
      buffers[back] = buffer;
      return { phase: "luminous", wanted: now.wanted, buffers, front: back };
    }
    case "no_artwork": {
      if (event.key !== now.wanted) return now;
      if (now.phase === "to_luminous") return { ...now, phase: "sunrise" };
      if (now.phase === "track_transition") return { ...now, phase: "to_sunrise" };
      return now;
    }
    case "cleared": {
      if (now.phase === "sunrise" || now.phase === "to_luminous") return sunrise;
      if (now.phase === "to_sunrise" && now.wanted === null) return now;
      return { ...now, phase: "to_sunrise", wanted: null };
    }
    case "faded": {
      if (now.phase !== "to_sunrise") return now;
      return { ...sunrise, wanted: now.wanted };
    }
  }
}
