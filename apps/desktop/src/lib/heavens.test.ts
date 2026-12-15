// <wtl> project: orca | file: apps/desktop/src/lib/heavens.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import {
  altAz,
  apply,
  brightnessOf,
  glowOf,
  greenwichSidereal,
  horizonOf,
  julianDay,
  levelFor,
  localSidereal,
  precession,
  project,
  REACH_RHO,
  redrawMs,
  scaleOf,
  starColour,
  starFrom,
  transpose,
  unproject,
  vectorOf,
} from "./heavens";

const RAD = Math.PI / 180;
const raDecOf = ([x, y, z]: [number, number, number]) => ({
  ra: (((Math.atan2(y, x) / RAD) % 360) + 360) % 360,
  dec: Math.asin(z) / RAD,
});

describe("time", () => {
  it("gives the Julian day of J2000", () => {
    expect(julianDay(new Date(Date.UTC(2000, 0, 1, 12)))).toBeCloseTo(2_451_545.0, 9);
  });

  it("gives Meeus' sidereal time of 1987 April 10, 0h UT (example 12.a)", () => {
    // 13h 10m 46.3668s
    const expected = (13 + 10 / 60 + 46.3668 / 3600) * 15;
    expect(greenwichSidereal(new Date(Date.UTC(1987, 3, 10)))).toBeCloseTo(expected, 4);
  });

  it("gives Meeus' sidereal time of 1987 April 10, 19h 21m UT (example 12.b)", () => {
    const expected = 128.7378734;
    expect(greenwichSidereal(new Date(Date.UTC(1987, 3, 10, 19, 21, 0)))).toBeCloseTo(expected, 3);
  });

  it("turns the sky once a sidereal day, about 15 degrees an hour", () => {
    const start = new Date(Date.UTC(2026, 11, 15, 3));
    const hour = new Date(start.getTime() + 3_600_000);
    const turned = (localSidereal(hour, -75) - localSidereal(start, -75) + 360) % 360;
    expect(turned).toBeCloseTo(15.041, 3);
    const sidereal = new Date(start.getTime() + 86_164_090.5);
    expect(Math.abs(((localSidereal(sidereal, 10) - localSidereal(start, 10) + 540) % 360) - 180)).toBeLessThan(1e-3);
  });
});

describe("precession", () => {
  it("moves theta Persei as Meeus' example 21.b does", () => {
    // J2000 place after its proper motion, and the place of 2028 November 13.19 TD.
    const when = new Date(Date.UTC(2028, 10, 13) + 0.19 * 86_400_000);
    const moved = raDecOf(apply(precession(when), vectorOf(41.054063, 49.22775)));
    expect(moved.ra).toBeCloseTo(41.547214, 3);
    expect(moved.dec).toBeCloseTo(49.348483, 3);
  });

  it("is a rotation", () => {
    const p = precession(new Date(Date.UTC(2026, 0, 1)));
    const back = apply(transpose(p), apply(p, [0.3, -0.5, Math.sqrt(1 - 0.34)]));
    expect(back[0]).toBeCloseTo(0.3, 12);
    expect(back[1]).toBeCloseTo(-0.5, 12);
  });
});

describe("the horizon", () => {
  it("puts the star on the meridian at the local sidereal time due south, at 90 - latitude + dec", () => {
    const when = new Date(Date.UTC(2026, 11, 15, 4));
    const lat = 40;
    const lon = -75;
    // A star of the date on the meridian: undo precession to get its J2000 vector.
    const lst = localSidereal(when, lon);
    const ofDate = vectorOf(lst, 10);
    const j2000 = apply(transpose(precession(when)), ofDate);
    const { alt, az } = altAz(apply(horizonOf(when, lat, lon), j2000));
    expect(alt).toBeCloseTo(90 - lat + 10, 6);
    expect(az).toBeCloseTo(180, 6);
  });

  it("puts the celestial pole at the latitude's height due north", () => {
    const when = new Date(Date.UTC(2026, 5, 1, 22));
    const pole = apply(transpose(precession(when)), [0, 0, 1]);
    const { alt, az } = altAz(apply(horizonOf(when, 51.5, 0), pole));
    expect(alt).toBeCloseTo(51.5, 6);
    expect(Math.min(az, 360 - az)).toBeLessThan(1e-6);
  });

  it("finds Vega near the zenith of a mid-latitude summer midnight", () => {
    // Vega (J2000 279.2347, +38.7837) culminates at local sidereal time 18h 37m.
    const when = new Date(Date.UTC(2026, 6, 15, 4, 0)); // about 00:00 local at 75 W
    const { alt } = altAz(apply(horizonOf(when, 40, -75), vectorOf(279.2347, 38.7837)));
    expect(alt).toBeGreaterThan(75);
  });
});

describe("the window", () => {
  it("puts the zenith in the middle, north up and east on the left", () => {
    expect(project([0, 0, 1])).toEqual([-0, 0]);
    const north = project([0, Math.SQRT1_2, Math.SQRT1_2]);
    expect(north[1]).toBeGreaterThan(0);
    const east = project([Math.SQRT1_2, 0, Math.SQRT1_2]);
    expect(east[0]).toBeLessThan(0);
  });

  it("goes back to the same direction", () => {
    const v: [number, number, number] = [0.2, -0.4, Math.sqrt(1 - 0.2)];
    const [x, y] = project(v);
    const back = unproject(x, y);
    for (let i = 0; i < 3; i += 1) expect(back[i]).toBeCloseTo(v[i]!, 12);
  });

  it("reaches 70 degrees from the zenith at the corners", () => {
    const [w, h] = [1650, 1110];
    const k = scaleOf(w, h);
    const corner = unproject(w / 2 / k, h / 2 / k);
    expect(Math.acos(corner[2]) / RAD).toBeCloseTo(70, 6);
    expect(Math.hypot(w / 2, h / 2) / k).toBeCloseTo(REACH_RHO, 9);
  });

  it("redraws often enough to keep the corners within a third of a pixel", () => {
    // A window of 1100 by 740 at 150 percent.
    const ms = redrawMs(1650, 1110);
    expect(ms).toBeGreaterThan(2000);
    expect(ms).toBeLessThan(10_000);
    // A 4K screen filled: sooner.
    expect(redrawMs(3840, 2160)).toBeLessThan(ms);
  });

  it("picks the coarsest Milky Way that is sharp enough", () => {
    const levels = [4096, 8192, 16384];
    expect(levelFor(800, 500, levels)).toBe(4096);
    expect(levelFor(3840, 2160, levels)).toBe(16384);
  });
});

describe("fades", () => {
  it("brings the Milky Way out only past astronomical twilight", () => {
    expect(glowOf(-12)).toBe(0);
    expect(glowOf(-18)).toBe(0);
    expect(glowOf(-19.5)).toBeCloseTo(0.5, 9);
    expect(glowOf(-25)).toBe(1);
  });

  it("brings the bright stars out first", () => {
    expect(brightnessOf(-1.5)).toBe(1);
    expect(brightnessOf(-1.44)).toBeGreaterThan(0.99);
    expect(brightnessOf(6.5)).toBe(0);
    expect(starFrom(brightnessOf(0))).toBeLessThan(starFrom(brightnessOf(5)));
    expect(starFrom(1)).toBe(0);
  });
});

describe("star colours", () => {
  it("makes hot stars blue-white and cool ones orange, never far from white", () => {
    const [r1, , b1] = starColour(-0.2);
    const [r2, , b2] = starColour(1.6);
    expect(b1).toBe(1);
    expect(r1).toBeLessThan(1);
    expect(r2).toBe(1);
    expect(b2).toBeLessThan(0.85);
    expect(Math.min(...starColour(1.6))).toBeGreaterThanOrEqual(0.5);
  });
});

describe("against astropy", () => {
  // From scripts/sky/reference.py (astropy 7, ICRS to AltAz at 40 N 75 W, no refraction). It
  // counts nutation and aberration as well, which Orca leaves out: they come to under 0.01
  // degrees, a sixth of a pixel at the corners of a window filling a 4K screen.
  const REFERENCE: [string, string, number, number, number, number][] = [
    ["2026-12-16T04:00:00Z", "Vega", 279.2347, 38.7837, -6.661875855293534, 337.1720436214447],
    ["2026-12-16T04:00:00Z", "Betelgeuse", 88.7929, 7.4071, 53.09770079845058, 146.82802685357814],
    ["2026-12-16T04:00:00Z", "Sirius", 101.2872, -16.7161, 26.003138265323948, 145.8677112843533],
    ["2026-12-16T04:00:00Z", "Deneb", 310.358, 45.2803, 11.22903563493178, 321.325843305057],
    ["2027-07-15T03:30:00Z", "Vega", 279.2347, 38.7837, 82.7911982753058, 96.56317648065422],
    ["2027-07-15T03:30:00Z", "Deneb", 310.358, 45.2803, 60.192095154869115, 66.14220235420623],
    ["2027-07-15T03:30:00Z", "Galactic centre", 266.4168, -29.0078, 20.90852576221047, 183.18704523063568],
  ];
  for (const [iso, name, ra, dec, alt, az] of REFERENCE) {
    it(`puts ${name} where astropy does at ${iso}`, () => {
      const found = altAz(apply(horizonOf(new Date(iso), 40, -75), vectorOf(ra, dec)));
      expect(Math.abs(found.alt - alt)).toBeLessThan(0.01);
      // Azimuth near the zenith swings fast; compare the separation on the sky instead.
      const separation =
        Math.acos(
          Math.min(
            1,
            Math.sin(found.alt * RAD) * Math.sin(alt * RAD) +
              Math.cos(found.alt * RAD) * Math.cos(alt * RAD) * Math.cos((found.az - az) * RAD),
          ),
        ) / RAD;
      expect(separation).toBeLessThan(0.01);
    });
  }
});
