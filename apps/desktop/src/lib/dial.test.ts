// <wtl> project: orca | file: apps/desktop/src/lib/dial.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import {
  angleOf,
  coast,
  COAST_S,
  dayOf,
  EVEN_DAY,
  follow,
  FOLLOW_S,
  minutesOf,
  phaseOf,
  ringColours,
  shortest,
  slowAt,
  springStep,
  sunShape,
  wrapMinutes,
} from "./dial";
import { SPRING_SMOOTH, SPRING_SNAPPY, springAt } from "./motion";
import { skyAt, SUNRISE_ELEVATION } from "./sky";

describe("the dial's clock", () => {
  it("has noon at the top, midnight at the bottom and the hours clockwise", () => {
    expect(angleOf(720)).toBe(0);
    expect(angleOf(1080)).toBe(90);
    expect(angleOf(0)).toBe(180);
    expect(angleOf(360)).toBe(270);
  });

  it("gives back the time it was asked the place of", () => {
    for (let minutes = 0; minutes < 1440; minutes += 7.25) {
      expect(minutesOf(angleOf(minutes))).toBeCloseTo(minutes, 9);
    }
  });

  it("takes any angle, also one from a hand that went round more than once", () => {
    expect(minutesOf(-90)).toBe(360);
    expect(minutesOf(450)).toBe(1080);
    expect(wrapMinutes(-1)).toBe(1439);
    expect(wrapMinutes(1440)).toBe(0);
  });

  it("goes the shorter way round, over midnight too", () => {
    expect(shortest(1430, 10)).toBe(20);
    expect(shortest(10, 1430)).toBe(-20);
    expect(shortest(100, 400)).toBe(300);
    expect(shortest(0, 720)).toBe(720);
  });
});

describe("the even day", () => {
  it("has the sun at the brightest sky's height at noon and on the horizon at six", () => {
    expect(EVEN_DAY.elevationAt(720)).toBeCloseTo(50, 9);
    expect(EVEN_DAY.elevationAt(360)).toBeCloseTo(0, 9);
    expect(EVEN_DAY.elevationAt(1080)).toBeCloseTo(0, 9);
    expect(EVEN_DAY.elevationAt(0)).toBeCloseTo(-50, 9);
  });

  it("is the same before noon as after", () => {
    for (let away = 0; away <= 720; away += 30) {
      expect(EVEN_DAY.elevationAt(720 - away)).toBeCloseTo(EVEN_DAY.elevationAt(720 + away), 9);
    }
  });

  it("is what the dial uses without a place", () => {
    expect(dayOf(null, new Date())).toBe(EVEN_DAY);
  });
});

describe("where the sun rests for the static Sunrise", () => {
  it("is the morning minute at which the sky is the static Sunrise", () => {
    expect(EVEN_DAY.still).toBeGreaterThan(EVEN_DAY.rise!);
    expect(EVEN_DAY.still).toBeLessThan(720);
    expect(EVEN_DAY.elevationAt(EVEN_DAY.still)).toBeCloseTo(SUNRISE_ELEVATION, 6);
    expect(skyAt(EVEN_DAY.elevationAt(EVEN_DAY.still)).backing).toBe("#fff7d9");
  });

  it("is found on the day of a place too, and is noon where the sun never stands there", () => {
    const equator = dayOf({ lat: 0, lon: -new Date(2026, 2, 20).getTimezoneOffset() / 4 }, new Date(2026, 2, 20));
    expect(equator.still).toBeGreaterThan(equator.rise!);
    expect(equator.still).toBeLessThan(720);
    expect(equator.elevationAt(equator.still)).toBeCloseTo(SUNRISE_ELEVATION, 1);
    // The pole in June: the sun goes round at about 23 degrees all day.
    expect(dayOf({ lat: 90, lon: 0 }, new Date(2026, 5, 21)).still).toBe(720);
  });
});

describe("the day of a place", () => {
  // The equator at the meridian this computer's clock is set by: the sun is up for about half
  // of the day there on every date, whatever the time zone of the machine that runs this.
  const zoneLongitude = -new Date(2026, 5, 21).getTimezoneOffset() / 4;
  const day = dayOf({ lat: 0, lon: Math.max(-180, Math.min(180, zoneLongitude)) }, new Date(2026, 5, 21));

  it("marks sunrise and sunset where the sun crosses the horizon", () => {
    expect(day.real).toBe(true);
    expect(day.rise).not.toBeNull();
    expect(day.set).not.toBeNull();
    expect(Math.abs(day.elevationAt(day.rise ?? 0))).toBeLessThan(0.01);
    expect(Math.abs(day.elevationAt(day.set ?? 0))).toBeLessThan(0.01);
  });

  it("has the sun up between them and down outside them", () => {
    const rise = day.rise ?? 0;
    const set = day.set ?? 0;
    const noonish = wrapMinutes(rise + wrapMinutes(set - rise) / 2);
    expect(day.elevationAt(noonish)).toBeGreaterThan(50);
    expect(day.elevationAt(wrapMinutes(noonish + 720))).toBeLessThan(-50);
  });

  it("names dawn before the sun is up and dusk after it is down", () => {
    expect(phaseOf(day, wrapMinutes((day.rise ?? 0) - 10))).toBe("dawn");
    expect(phaseOf(day, wrapMinutes((day.set ?? 0) + 10))).toBe("dusk");
    expect(phaseOf(day, wrapMinutes((day.rise ?? 0) + 10))).toBe("golden");
  });

  it("marks no sunrise where the sun does not set that day", () => {
    const polar = dayOf({ lat: 80, lon: 0 }, new Date(2026, 5, 21));
    expect(polar.rise).toBeNull();
    expect(polar.set).toBeNull();
    expect(polar.elevationAt(0)).toBeGreaterThan(0);
  });
});

describe("the parts of the even day", () => {
  it("run from day through dusk to night and back", () => {
    expect(phaseOf(EVEN_DAY, 720)).toBe("day");
    expect(phaseOf(EVEN_DAY, 1070)).toBe("golden");
    expect(phaseOf(EVEN_DAY, 1090)).toBe("dusk");
    expect(phaseOf(EVEN_DAY, 1150)).toBe("twilight");
    expect(phaseOf(EVEN_DAY, 0)).toBe("night");
    expect(phaseOf(EVEN_DAY, 350)).toBe("dawn");
  });
});

describe("the ring", () => {
  it("is drawn in the sky's own colours, and closes on itself", () => {
    const colours = ringColours(EVEN_DAY);
    for (const colour of colours) expect(colour).toMatch(/^#[0-9a-f]{6}$/);
    expect(colours.length).toBe(73);
    expect(colours[0]).toBe(colours[72]);
    expect(colours[0]).toBe(skyAt(50).backing);
    expect(colours[36]).toBe(skyAt(-50).backing);
    expect(colours[18]).toBe(skyAt(0).backing);
  });
});

describe("the sun's shape", () => {
  it("is a sun with all its rays by day and a crescent at night", () => {
    expect(sunShape(30)).toEqual({ rays: 1, moon: 0 });
    expect(sunShape(-30)).toEqual({ rays: 0, moon: 1 });
  });

  it("changes with every part of a degree in between, never in one step", () => {
    let before = sunShape(8);
    for (let elevation = 7.9; elevation >= -14; elevation -= 0.1) {
      const here = sunShape(elevation);
      expect(Math.abs(here.rays - before.rays)).toBeLessThan(0.02);
      expect(Math.abs(here.moon - before.moon)).toBeLessThan(0.02);
      before = here;
    }
  });
});

describe("the spring, stepped", () => {
  it("is the spring of lib/motion.ts when it starts at rest", () => {
    for (const spring of [SPRING_SMOOTH, SPRING_SNAPPY]) {
      let at = 0;
      let speed = 0;
      for (let frame = 1; frame <= 60; frame += 1) {
        [at, speed] = springStep(spring, at, speed, 1, 1 / 60);
        expect(at).toBeCloseTo(springAt(spring, frame / 60), 9);
      }
    }
  });

  it("gives the same place in one long step as in many short ones", () => {
    let at = 0.3;
    let speed = 2;
    for (let i = 0; i < 100; i += 1) [at, speed] = springStep(SPRING_SMOOTH, at, speed, 1, 0.002);
    const [once] = springStep(SPRING_SMOOTH, 0.3, 2, 1, 0.2);
    expect(at).toBeCloseTo(once, 9);
  });

  it("turned round half way goes on from where it is, at the speed it had", () => {
    let at = 0;
    let speed = 0;
    for (let frame = 0; frame < 8; frame += 1) [at, speed] = springStep(SPRING_SMOOTH, at, speed, 1, 1 / 60);
    const [next, after] = springStep(SPRING_SNAPPY, at, speed, 0, 1e-6);
    expect(next).toBeCloseTo(at, 4);
    expect(after).toBeCloseTo(speed, 2);
  });

  it("never passes its target from rest", () => {
    let at = 0;
    let speed = 0;
    for (let frame = 0; frame < 240; frame += 1) {
      [at, speed] = springStep(SPRING_SMOOTH, at, speed, 1, 1 / 60);
      expect(at).toBeLessThanOrEqual(1);
    }
    expect(at).toBeCloseTo(1, 6);
  });
});

describe("a sun that follows the hand", () => {
  it("goes part of the way in a frame and never past the hand", () => {
    const go = follow(100, 1 / 60);
    expect(go).toBeGreaterThan(0);
    expect(go).toBeLessThan(100);
    expect(follow(-100, 1 / 60)).toBeCloseTo(-go, 10);
  });

  it("has two thirds of the way behind it after the time it is given", () => {
    expect(follow(100, FOLLOW_S)).toBeCloseTo(100 * (1 - Math.exp(-1)), 10);
  });

  it("goes the same way in two short frames as in one long one", () => {
    const first = follow(100, 1 / 120);
    const two = first + follow(100 - first, 1 / 120);
    expect(two).toBeCloseTo(follow(100, 1 / 60), 10);
  });

  it("closes the last twentieth of a minute in one step", () => {
    expect(follow(0.04, 1 / 60)).toBe(0.04);
    expect(follow(-0.04, 1 / 60)).toBe(-0.04);
    expect(follow(0, 1 / 60)).toBe(0);
  });

  it("takes its time in the measure the hand is nearer the middle, up to four times", () => {
    expect(slowAt(106, 106)).toBe(1);
    expect(slowAt(200, 106)).toBe(1);
    expect(slowAt(53, 106)).toBe(2);
    expect(slowAt(14, 106)).toBe(4);
    expect(slowAt(0, 106)).toBe(4);
    expect(follow(100, 1 / 60, 2)).toBeCloseTo(follow(100, 1 / 120), 10);
  });
});

describe("a sun let go while it moves", () => {
  it("comes to rest after its speed times the time it takes to lose it", () => {
    let travelled = 0;
    let speed = 600;
    for (let frame = 0; frame < 600; frame += 1) {
      const [travel, left] = coast(speed, 1 / 60);
      travelled += travel;
      speed = left;
    }
    expect(travelled).toBeCloseTo(600 * COAST_S, 3);
    expect(Math.abs(speed)).toBeLessThan(0.001);
  });

  it("goes the way it was thrown", () => {
    expect(coast(-300, 0.1)[0]).toBeLessThan(0);
    expect(coast(300, 0.1)[0]).toBeGreaterThan(0);
  });
});
