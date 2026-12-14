// <wtl> project: orca | file: apps/desktop/src/lib/sun.ts | author: watchthelight </wtl>
// Where the sun is, for the live sky (docs/design/live-sky.md). The maths are NOAA's own solar
// equations (gml.noaa.gov/grad/solcalc/solareqns.PDF, a United States government work in the
// public domain), written out here from the formulas, not copied from any library. Good to a
// hundredth of a degree, which is far finer than the sky needs.
//
// It works from UTC and a longitude, so the device's time zone never enters: the same instant
// gives the same answer wherever the clock is set.

const RAD = Math.PI / 180;

/** The day of the year in UTC, 1 on 1 January, as a whole number. */
function dayOfYearUtc(date: Date): number {
  const start = Date.UTC(date.getUTCFullYear(), 0, 1);
  const here = Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate());
  return Math.floor((here - start) / 86_400_000) + 1;
}

/** The sun's place in the sky at an instant, seen from a point on the ground. */
export interface SunPosition {
  /** Degrees above the horizon: positive by day, negative at night. */
  elevation: number;
  /** Degrees clockwise from true north: 90 is due east, 180 due south, 270 due west. */
  azimuth: number;
}

/**
 * The sun's elevation and azimuth for a moment and a place.
 * @param when the instant (its UTC fields are read).
 * @param latitude degrees north, -90 to 90.
 * @param longitude degrees east, -180 to 180.
 */
export function sunPosition(when: Date, latitude: number, longitude: number): SunPosition {
  const hours =
    when.getUTCHours() + when.getUTCMinutes() / 60 + when.getUTCSeconds() / 3600;
  // Fractional year, in radians.
  const g = ((2 * Math.PI) / 365) * (dayOfYearUtc(when) - 1 + (hours - 12) / 24);

  const eqTime =
    229.18 *
    (0.000075 +
      0.001868 * Math.cos(g) -
      0.032077 * Math.sin(g) -
      0.014615 * Math.cos(2 * g) -
      0.040849 * Math.sin(2 * g)); // minutes

  const decl =
    0.006918 -
    0.399912 * Math.cos(g) +
    0.070257 * Math.sin(g) -
    0.006758 * Math.cos(2 * g) +
    0.000907 * Math.sin(2 * g) -
    0.002697 * Math.cos(3 * g) +
    0.00148 * Math.sin(3 * g); // radians

  // True solar time in hours, then the hour angle in degrees.
  const trueSolarHours = hours + eqTime / 60 + longitude / 15;
  const hourAngle = (trueSolarHours - 12) * 15; // degrees

  const latRad = latitude * RAD;
  const haRad = hourAngle * RAD;

  const cosZenith =
    Math.sin(latRad) * Math.sin(decl) + Math.cos(latRad) * Math.cos(decl) * Math.cos(haRad);
  const zenith = Math.acos(Math.min(1, Math.max(-1, cosZenith)));
  const elevation = 90 - zenith / RAD;

  // Azimuth, measured clockwise from north.
  const sinZenith = Math.sin(zenith);
  let azimuth: number;
  if (sinZenith < 1e-6) {
    azimuth = 180;
  } else {
    const cosAz =
      (Math.sin(latRad) * Math.cos(zenith) - Math.sin(decl)) / (Math.cos(latRad) * sinZenith);
    const base = Math.acos(Math.min(1, Math.max(-1, cosAz))) / RAD;
    azimuth = hourAngle > 0 ? 360 - base : base;
  }

  return { elevation, azimuth };
}
