// <wtl> project: orca | file: apps/desktop/src/lib/known.test.ts | author: watchthelight </wtl>
import { beforeEach, describe, expect, it } from "vitest";
import { forget, keep, know, known } from "./known";

describe("what a screen read the last time", () => {
  beforeEach(() => forget());

  it("is not known before the first reading", () => {
    expect(known("usage")).toBeUndefined();
  });

  it("is known after a reading, and after a save", async () => {
    expect(await keep("usage", () => Promise.resolve({ on: true }))).toEqual({ on: true });
    expect(known("usage")).toEqual({ on: true });
    know("usage", { on: false });
    expect(known("usage")).toEqual({ on: false });
  });

  it("stays as it was when a reading fails", async () => {
    know("friends", { on: true });
    await expect(keep("friends", () => Promise.reject(new Error("network")))).rejects.toThrow("network");
    expect(known("friends")).toEqual({ on: true });
  });

  it("keeps a null answer apart from no answer", async () => {
    await keep("avatar", () => Promise.resolve(null));
    expect(known("avatar")).toBeNull();
    forget("avatar");
    expect(known("avatar")).toBeUndefined();
  });
});
