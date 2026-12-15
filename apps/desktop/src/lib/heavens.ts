// <wtl> project: orca | file: apps/desktop/src/lib/heavens.ts | author: watchthelight </wtl>
// Where the stars and the Milky Way stand over the listener's place at an instant
// (docs/design/milky-way.md). Everything here is arithmetic; chrome/Stars.svelte draws with it.
//
// The sky is seen lying on one's back with the head to the north: the zenith in the middle of the
// window, north at the top, east on the left and west on the right, as a star chart held over the
// head. The window shows the sky in a stereographic projection, which keeps the shapes of the
// constellations, out to `REACH` degrees from the zenith at the corners.
//
// The maths are Meeus, "Astronomical Algorithms" (2nd ed.): the Julian day (ch. 7), the mean
// sidereal time at Greenwich (ch. 12, formula 12.4) and the precession of the equinoxes from J2000
// (ch. 21, formulas 21.2 and 21.4), written out here from the formulas. Nutation and aberration
// (under 0.01 degrees) and refraction (under 0.05 degrees at the corners, where nothing is higher
// than 20 degrees) are left out: none of them comes to a pixel.

const RAD = Math.PI / 180;

/** How far from the zenith the corners of the window reach, in degrees. */
export const REACH = 70;

/** The stereographic radius of the corners: 2 tan(REACH / 2). */
export const REACH_RHO = 2 * Math.tan((REACH * RAD) / 2);

/** The Julian day of an instant. */
export function julianDay(when: Date): number {
  return when.getTime() / 86_400_000 + 2_440_587.5;
}

/** The mean sidereal time at Greenwich, in degrees, 0 to 360. */
export function greenwichSidereal(when: Date): number {
  const d = julianDay(when) - 2_451_545.0;
  const t = d / 36_525;
  const theta = 280.46061837 + 360.98564736629 * d + 0.000387933 * t * t - (t * t * t) / 38_710_000;
  return ((theta % 360) + 360) % 360;
}

/** The local sidereal time, in degrees: the right ascension that stands on the meridian. */
export function localSidereal(when: Date, longitude: number): number {
  return (((greenwichSidereal(when) + longitude) % 360) + 360) % 360;
}

/** A 3 by 3 matrix, row by row. */
export type Matrix = [number, number, number, number, number, number, number, number, number];

export function multiply(a: Matrix, b: Matrix): Matrix {
  const out = new Array<number>(9).fill(0) as Matrix;
  for (let r = 0; r < 3; r += 1)
    for (let c = 0; c < 3; c += 1)
      out[r * 3 + c] = a[r * 3]! * b[c]! + a[r * 3 + 1]! * b[3 + c]! + a[r * 3 + 2]! * b[6 + c]!;
  return out;
}

export function transpose(m: Matrix): Matrix {
  return [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]];
}

export function apply(m: Matrix, v: readonly [number, number, number]): [number, number, number] {
  return [
    m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
    m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
    m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
  ];
}

/**
 * The precession from the J2000 equator and equinox to those of an instant (Meeus 21.2 with the
 * IAU 1976 angles). It takes a unit vector of J2000 to the same star's vector of the date.
 */
export function precession(when: Date): Matrix {
  const t = (julianDay(when) - 2_451_545.0) / 36_525;
  const arcsec = RAD / 3600;
  const zeta = (2306.2181 * t + 0.30188 * t * t + 0.017998 * t * t * t) * arcsec;
  const z = (2306.2181 * t + 1.09468 * t * t + 0.018203 * t * t * t) * arcsec;
  const theta = (2004.3109 * t - 0.42665 * t * t - 0.041833 * t * t * t) * arcsec;
  const [cz, sz] = [Math.cos(zeta), Math.sin(zeta)];
  const [cZ, sZ] = [Math.cos(z), Math.sin(z)];
  const [ct, st] = [Math.cos(theta), Math.sin(theta)];
  return [
    cz * ct * cZ - sz * sZ,
    -sz * ct * cZ - cz * sZ,
    -st * cZ,
    cz * ct * sZ + sz * cZ,
    -sz * ct * sZ + cz * cZ,
    -st * sZ,
    cz * st,
    -sz * st,
    ct,
  ];
}

/**
 * From J2000 to the listener's horizon at an instant: a star's J2000 unit vector goes to
 * (east, north, up). The sky turns once a sidereal day through the local sidereal time in it.
 */
export function horizonOf(when: Date, latitude: number, longitude: number): Matrix {
  const lst = localSidereal(when, longitude) * RAD;
  const phi = latitude * RAD;
  const [ct, st] = [Math.cos(lst), Math.sin(lst)];
  const [cp, sp] = [Math.cos(phi), Math.sin(phi)];
  const toHorizon: Matrix = [-st, ct, 0, -sp * ct, -sp * st, cp, cp * ct, cp * st, sp];
  return multiply(toHorizon, precession(when));
}

/** A J2000 unit vector from right ascension and declination in degrees. */
export function vectorOf(ra: number, dec: number): [number, number, number] {
  const a = ra * RAD;
  const d = dec * RAD;
  return [Math.cos(d) * Math.cos(a), Math.cos(d) * Math.sin(a), Math.sin(d)];
}

/** Altitude and azimuth (from north through east) in degrees of a horizon vector. */
export function altAz([east, north, up]: readonly [number, number, number]): { alt: number; az: number } {
  return {
    alt: Math.asin(Math.max(-1, Math.min(1, up))) / RAD,
    az: (((Math.atan2(east, north) / RAD) % 360) + 360) % 360,
  };
}

/**
 * Where a horizon vector falls in the window, in stereographic units from the middle, with x to
 * the right (west) and y up (north). The corners are at `REACH_RHO`.
 */
export function project([east, north, up]: readonly [number, number, number]): [number, number] {
  const k = 2 / (1 + up);
  return [-east * k, north * k];
}

/** The way back: the horizon vector under a point of the window. */
export function unproject(x: number, y: number): [number, number, number] {
  const rho2 = x * x + y * y;
  const up = (4 - rho2) / (4 + rho2);
  const half = (1 + up) / 2;
  return [-x * half, y * half, up];
}

/** Device pixels for one stereographic unit, for a canvas of this size in device pixels. */
export function scaleOf(width: number, height: number): number {
  return Math.hypot(width, height) / 2 / REACH_RHO;
}

/**
 * How many device pixels the sky's turning carries a star at the corners in one second: the
 * fastest anything moves. The sky turns 360.9856 degrees a day, and the stereographic projection
 * is 1 / cos^2(z / 2) times wider at a distance z from the middle than at the middle.
 */
export function driftPerSecond(width: number, height: number): number {
  const turn = (360.98564736629 / 86_400) * RAD;
  const widening = 1 / Math.cos((REACH * RAD) / 2) ** 2;
  return turn * scaleOf(width, height) * widening;
}

/** The longest the drawn sky may wait before it is drawn again, so nothing in it lags the real
 * sky by more than `lag` device pixels. Never under a second, never over a minute. */
export function redrawMs(width: number, height: number, lag = 0.35): number {
  const ms = (lag / driftPerSecond(width, height)) * 1000;
  return Math.round(Math.min(60_000, Math.max(1000, ms)));
}

/** The Milky Way comes out once the sun is past astronomical twilight, where the sky is at its
 * darkest, and is all there at the second elevation. */
export const GLOW_FROM = -18;
export const GLOW_FULL = -21;

/** How far the Milky Way is out, 0 to 1, for a sun elevation in degrees. */
export function glowOf(elevation: number): number {
  const out = Math.min(1, Math.max(0, (GLOW_FROM - elevation) / (GLOW_FROM - GLOW_FULL)));
  return out * out * (3 - 2 * out);
}

/** The faintest star drawn, in V magnitudes: the eye's limit under a dark sky. */
export const FAINTEST = 6.5;

/**
 * How bright a star is drawn, 0 to 1, from its magnitude: 1 for the brightest stars of the sky
 * (magnitude -1.5 and brighter), 0 at the eye's limit.
 */
export function brightnessOf(magnitude: number): number {
  return Math.min(1, Math.max(0, (FAINTEST - magnitude) / 8));
}

/** How much of the way out one star takes to come up (as the old seeded sky had it). */
export const STAR_RISE = 0.3;

/** How far the stars must be out (0 to 1) before a star of this brightness begins to show: the
 * bright ones first, as in a sky that is going dark. */
export function starFrom(brightness: number): number {
  return (1 - STAR_RISE) * (1 - brightness);
}

/** The place the sky is seen from when none is set: the latitude of the dial's even day, and the
 * longitude of the middle of this computer's time zone, so the sky's hours match the clock's. */
export function placeOrDefault(
  place: { lat: number; lon: number } | null,
  when: Date,
): { lat: number; lon: number } {
  if (place !== null) return place;
  const lon = -when.getTimezoneOffset() / 4;
  return { lat: 40, lon: Math.max(-180, Math.min(180, lon)) };
}

/** The instant of a time of day on this computer's clock, today. */
export function instantOf(minutes: number, today: Date): Date {
  return new Date(today.getFullYear(), today.getMonth(), today.getDate(), 0, 0, 0, Math.round(minutes * 60_000));
}

/** Which tiled level of the Milky Way a canvas needs: the coarsest whose pixels per degree are at
 * least the canvas's at the corners. Levels are given by width in pixels, coarsest first. */
export function levelFor(width: number, height: number, levels: readonly number[]): number {
  const widening = 1 / Math.cos((REACH * RAD) / 2) ** 2;
  const perDegree = scaleOf(width, height) * RAD * widening;
  for (const level of levels) if (level / 360 >= perDegree) return level;
  return levels[levels.length - 1]!;
}

/**
 * The colour of a star from its B-V index, its brightest channel 1. The temperature is
 * Ballesteros' formula (2012); the colour of a black body at that temperature is Tanner Helland's
 * fit to Mitchell Charity's table. Half of it is given, because the eye sees little colour in a
 * point of light at night.
 */
export function starColour(bv: number): [number, number, number] {
  const b = Math.max(-0.4, Math.min(2, bv));
  const kelvin = 4600 * (1 / (0.92 * b + 1.7) + 1 / (0.92 * b + 0.62));
  const t = kelvin / 100;
  const red = t <= 66 ? 255 : 329.698727446 * (t - 60) ** -0.1332047592;
  const green = t <= 66 ? 99.4708025861 * Math.log(t) - 161.1195681661 : 288.1221695283 * (t - 60) ** -0.0755148492;
  const blue = t >= 66 ? 255 : t <= 19 ? 0 : 138.5177312231 * Math.log(t - 10) - 305.0447927307;
  const raw = [red, green, blue].map((c) => Math.min(255, Math.max(0, c)) / 255);
  const half = raw.map((c) => 0.5 + 0.5 * c);
  const top = Math.max(...half);
  return half.map((c) => c / top) as [number, number, number];
}
