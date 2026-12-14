// <wtl> project: orca | file: apps/desktop/src/lib/copy.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { copyText } from "./copy";

describe("a copy to the clipboard", () => {
  it("is reported as done only when the clipboard took it", async () => {
    const taken: string[] = [];
    expect(await copyText("KVXPQMRT", (text) => Promise.resolve(void taken.push(text)))).toBe(true);
    expect(taken).toEqual(["KVXPQMRT"]);
  });

  it("is reported as failed when Windows refuses it", async () => {
    expect(await copyText("KVXPQMRT", () => Promise.reject(new Error("NotAllowedError")))).toBe(false);
  });

  it("says so each time: a refusal after a success is not covered by the earlier success", async () => {
    let allowed = true;
    const write = (): Promise<void> => (allowed ? Promise.resolve() : Promise.reject(new Error("denied")));
    expect(await copyText("a", write)).toBe(true);
    allowed = false;
    expect(await copyText("a", write)).toBe(false);
  });
});
