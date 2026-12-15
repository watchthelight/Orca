// <wtl> project: orca | file: apps/desktop/src/lib/friends.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { friends as words } from "../strings/friends";
import { cancelOf, changedFriends, changeThenRead, cleanCode, type Friend, type FriendsPage } from "./friends";

describe("a change to the friends and the read after it", () => {
  const list = { friends: ["Sam"] };

  it("is done and fresh when both went through", async () => {
    const outcome = await changeThenRead(() => Promise.resolve(), () => Promise.resolve(list));
    expect(outcome).toEqual({ done: true, failure: null, page: list, stale: false });
  });

  it("stays done when only the read after it failed, and calls the list stale", async () => {
    const outcome = await changeThenRead(
      () => Promise.resolve(),
      () => Promise.reject(new Error("network")),
    );
    expect(outcome.done).toBe(true);
    expect(outcome.failure).toBeNull();
    expect(outcome.stale).toBe(true);
    expect(outcome.page).toBeNull();
  });

  it("is not done when the change failed, and does not read the list then", async () => {
    let read = 0;
    const why = new Error("not_found");
    const outcome = await changeThenRead(
      () => Promise.reject(why),
      () => Promise.resolve(void (read += 1)),
    );
    expect(outcome.done).toBe(false);
    expect(outcome.failure).toBe(why);
    expect(outcome.stale).toBe(false);
    expect(read).toBe(0);
  });
});

describe("taking back a request, on the list as it is now", () => {
  const person = (id: string) => ({ id, name: id, hue: 0, has_picture: false });
  const friend = (id: string) => ({ ...person(id), since_ms: 0, online: false, hosting: null, together: null });
  const page = (friends: string[], outgoing: string[]): FriendsPage => ({
    friends: friends.map(friend),
    incoming: [],
    outgoing: outgoing.map(person),
  });

  it("takes it back while it is still out", () => {
    expect(cancelOf(page(["kai"], ["sam"]), "sam")).toBe("cancel");
  });

  it("does not end a friendship that began while the list on show was old", () => {
    // The service has one call for both. Sent now, it would unfriend Sam.
    expect(cancelOf(page(["kai", "sam"], []), "sam")).toBe("friends");
  });

  it("says so when the request is simply gone", () => {
    expect(cancelOf(page(["kai"], []), "sam")).toBe("gone");
  });
});

describe("the words of a friend request", () => {
  it("do not call it sent when the service said the two are friends", () => {
    expect(words.nowFriends).not.toMatch(/sent|request/i);
    expect(words.friendsWith("Sam")).not.toMatch(/sent|request/i);
    expect(words.acceptedMeanwhile("Sam")).toContain("Sam");
  });


  it("keep a request to be friends apart from asking to join a Pod", () => {
    expect(words.join).toBe("Ask to join");
    for (const said of [words.add, words.requestSent, words.cancelRequest, words.friendAsked("Sam")]) {
      expect(said.toLowerCase()).toContain("request");
      expect(said).not.toMatch(/\bask/i);
    }
  });

  it("read a typed code whatever its spacing and case", () => {
    expect(cleanCode(" kvxp-qmrt ")).toBe("KVXPQMRT");
  });
});

describe("who is marked after the list was read again", () => {
  const friend = (id: string, online: boolean, people: number | null = null): Friend => ({
    id,
    name: id,
    hue: 0,
    has_picture: false,
    since_ms: 0,
    online,
    hosting: people === null ? null : { provider: "spotify", people, seats: 8 },
    together: null,
  });
  const page = (...friends: Friend[]): FriendsPage => ({ friends, incoming: [], outgoing: [] });

  it("is nobody at the first reading", () => {
    expect(changedFriends(null, page(friend("a", true)))).toEqual([]);
  });

  it("is nobody when the list is as it was", () => {
    expect(changedFriends(page(friend("a", true, 2)), page(friend("a", true, 2)))).toEqual([]);
  });

  it("is whoever came online, began to host, or whose Pod filled", () => {
    const before = page(friend("a", false), friend("b", true), friend("c", true, 2), friend("d", true));
    const after = page(friend("a", true), friend("b", true, 1), friend("c", true, 3), friend("d", true));
    expect(changedFriends(before, after)).toEqual(["a", "b", "c"]);
  });

  it("is not somebody who is new in the list", () => {
    expect(changedFriends(page(friend("a", true)), page(friend("a", true), friend("b", true)))).toEqual([]);
  });
});
