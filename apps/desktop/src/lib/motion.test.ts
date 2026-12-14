// <wtl> project: orca | file: apps/desktop/src/lib/motion.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import tokens from "../styles/tokens.css?raw";
import { bezier, label, screen, soft } from "./enter";
import {
  DURATION,
  EASE,
  SOFT_PX,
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
    expect(DURATION.screenOut).toBeLessThan(DURATION.screen);
  });
});

describe("one screen giving way to the next", () => {
  const node = {} as Element;

  it("lets the old one leave faster than the new one arrives, and the two overlap", () => {
    const arriving = screen(node)({ direction: "in" });
    const leaving = screen(node)({ direction: "out" });
    expect(arriving.duration).toBe(DURATION.screen);
    expect(arriving.delay).toBe(DURATION.screenLag);
    expect(leaving.duration).toBe(DURATION.screenOut);
    expect(leaving.delay ?? 0).toBe(0);
    expect(leaving.duration).toBeLessThan(arriving.duration);
    // The new screen starts before the old one has gone, so the window is never empty.
    expect(arriving.delay ?? 0).toBeLessThan(leaving.duration);
    // And all of it is over in the time a screen change may take.
    expect((arriving.delay ?? 0) + arriving.duration).toBeLessThanOrEqual(300);
  });

  it("turns a screen that is called back at once, with no hold-back", () => {
    // One element through its life: it arrives held back, is told to leave, and is called
    // back before it has gone. Then a later, ordinary arrival of another is held back again.
    const one = {} as Element;
    const ways = screen(one);
    expect(ways({ direction: "in" }).delay).toBe(DURATION.screenLag);
    ways({ direction: "out" });
    expect(ways({ direction: "in" }).delay).toBe(0);
    expect(ways({ direction: "in" }).delay).toBe(DURATION.screenLag);
    // The column inside it keeps the same rule, and keeps its own count.
    const column = {} as Element;
    const softly = soft(column);
    softly({ direction: "out" });
    expect(softly({ direction: "in" }).delay).toBe(0);
    expect(screen({} as Element)({ direction: "in" }).delay).toBe(DURATION.screenLag);
  });

  it("moves nothing and changes no size: opacity, and a small blur on small things", () => {
    const all = [screen, soft, label].flatMap((move) =>
      (["in", "out"] as const).flatMap((direction) => [0, 0.5, 1].map((t) => move(node)({ direction }).css(t))),
    );
    for (const css of all) expect(css).not.toMatch(/transform|scale|translate|width|height/);
    expect(screen(node)({ direction: "in" }).css(0.5)).toBe("opacity: 0.5");
    expect(soft(node)({ direction: "in" }).css(1)).toBe("filter: blur(0.000px)");
    expect(soft(node)({ direction: "out" }).css(0)).toBe(`filter: blur(${SOFT_PX.toFixed(3)}px)`);
    expect(SOFT_PX).toBeLessThanOrEqual(2);
  });

  it("follows the same curves as the stylesheet", () => {
    for (const curve of [bezier(0, 0, 0, 1), bezier(0.3, 0, 1, 1)]) {
      expect(curve(0)).toBe(0);
      expect(curve(1)).toBe(1);
      let last = 0;
      for (let x = 0; x <= 1; x += 0.01) {
        const y = curve(x);
        expect(y).toBeGreaterThanOrEqual(last - 1e-9);
        last = y;
      }
    }
    // Arriving is fast at first, leaving slow at first.
    expect(bezier(0, 0, 0, 1)(0.25)).toBeGreaterThan(0.5);
    expect(bezier(0.3, 0, 1, 1)(0.25)).toBeLessThan(0.25);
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
