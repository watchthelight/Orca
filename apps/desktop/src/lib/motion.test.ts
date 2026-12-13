// <wtl> project: orca | file: apps/desktop/src/lib/motion.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import tokens from "../styles/tokens.css?raw";
import {
  DURATION,
  EASE,
  SPRING_SMOOTH,
  SPRING_SNAPPY,
  springAt,
  springDuration,
  springEasing,
} from "./motion";



function cssValue(name: string): string {
  const found = new RegExp(`${name}:\\s*([^;]+);`).exec(tokens);
  if (found?.[1] === undefined) throw new Error(`tokens.css has no ${name}`);
  return found[1].trim();
}

const kebab = (name: string): string => name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

describe("motion tokens", () => {
  it("are the same in CSS and in lib/motion.ts", () => {
    for (const [name, ms] of Object.entries(DURATION)) {
      expect(cssValue(`--t-${kebab(name)}`), name).toBe(`${ms}ms`);
    }
    expect(cssValue("--ease")).toBe(EASE.standard);
    expect(cssValue("--ease-enter")).toBe(EASE.enter);
    expect(cssValue("--ease-exit")).toBe(EASE.exit);
    expect(cssValue("--ease-ambient")).toBe(EASE.ambient);
  });

  it("let things leave faster than they arrive", () => {
    expect(DURATION.exit).toBeLessThan(DURATION.enter);
    expect(DURATION.menuOut).toBeLessThan(DURATION.menuIn);
  });
});

describe("springs", () => {
  it("never pass their target, so nothing bounces", () => {
    for (const spring of [SPRING_SMOOTH, SPRING_SNAPPY]) {
      let last = 0;
      for (let t = 0; t <= 2; t += 0.001) {
        const value = springAt(spring, t);
        expect(value).toBeLessThanOrEqual(1);
        expect(value).toBeGreaterThanOrEqual(last);
        last = value;
      }
    }
  });

  it("settle in a time that fits the interaction", () => {
    expect(springDuration(SPRING_SNAPPY)).toBeLessThan(springDuration(SPRING_SMOOTH));
    expect(springDuration(SPRING_SMOOTH)).toBeLessThan(800);
  });

  it("become a CSS linear() curve that starts at 0 and ends at 1", () => {
    const easing = springEasing(SPRING_SMOOTH);
    expect(easing.startsWith("linear(0, ")).toBe(true);
    expect(easing.endsWith(", 1)")).toBe(true);
  });
});
