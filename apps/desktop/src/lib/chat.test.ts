// <wtl> project: orca | file: apps/desktop/src/lib/chat.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { afterSent, atEnd, unreadLabel } from "./chat";

describe("the chat field after a send", () => {
  it("is empty when nothing was typed meanwhile", () => {
    expect(afterSent("What should we play next?", "What should we play next?")).toBe("");
    expect(afterSent("  hello ", "  hello ")).toBe("");
  });

  it("keeps what was typed behind the line while it was on its way", () => {
    expect(afterSent("What should we play next? I can queue the acoustic version.", "What should we play next?")).toBe(
      "I can queue the acoustic version.",
    );
  });

  it("leaves a field that was written anew", () => {
    expect(afterSent("something else", "What should we play next?")).toBe("something else");
    expect(afterSent("", "gone")).toBe("");
  });
});

describe("the chat list and a new line", () => {
  it("follows only when the end is in view", () => {
    expect(atEnd({ scrollTop: 273, scrollHeight: 673, clientHeight: 400 })).toBe(true);
    expect(atEnd({ scrollTop: 240, scrollHeight: 673, clientHeight: 400 })).toBe(true);
    expect(atEnd({ scrollTop: 0, scrollHeight: 673, clientHeight: 400 })).toBe(false);
  });
});

describe("the count on the chat button", () => {
  it("counts out up to nine and says there are more after that", () => {
    expect(unreadLabel(1)).toBe("1");
    expect(unreadLabel(9)).toBe("9");
    expect(unreadLabel(10)).toBe("9+");
    expect(unreadLabel(240)).toBe("9+");
  });

  it("says nothing when nothing is new", () => {
    expect(unreadLabel(0)).toBe("");
    expect(unreadLabel(-2)).toBe("");
    expect(unreadLabel(Number.NaN)).toBe("");
  });
});
