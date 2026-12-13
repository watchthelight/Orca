// <wtl> project: orca | file: apps/desktop/src/lib/accounts.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";

import { parseAccounts, signInFailure } from "./accounts";

describe("parseAccounts", () => {
  it("reads what the shell sends", () => {
    expect(
      parseAccounts([{ player: "tidal", available: true, signed_in: false, waiting: true }]),
    ).toEqual([{ player: "tidal", available: true, signedIn: false, waiting: true, throughPlayer: false }]);
    expect(
      parseAccounts([
        { player: "spotify", available: true, signed_in: true, waiting: false, through_player: true },
      ]),
    ).toEqual([{ player: "spotify", available: true, signedIn: true, waiting: false, throughPlayer: true }]);
  });

  it("refuses an unknown player and a missing field", () => {
    expect(
      parseAccounts([{ player: "other", available: true, signed_in: true, waiting: false }]),
    ).toBeNull();
    expect(parseAccounts([{ player: "spotify", available: true }])).toBeNull();
    expect(parseAccounts("spotify")).toBeNull();
  });
});

describe("signInFailure", () => {
  it("keeps the kinds the shell names", () => {
    expect(signInFailure({ kind: "busy" })).toEqual({ kind: "busy" });
    expect(signInFailure({ kind: "failed", detail: "the sign-in port is in use" })).toEqual({
      kind: "failed",
      detail: "the sign-in port is in use",
    });
  });

  it("turns anything else into a failure with its text", () => {
    expect(signInFailure(new Error("no answer"))).toEqual({ kind: "failed", detail: "no answer" });
    expect(signInFailure({ kind: "new" })).toEqual({ kind: "failed", detail: "[object Object]" });
  });
});
