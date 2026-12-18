// <wtl> project: orca | file: apps/desktop/src/webcontrol-page.test.js | author: watchthelight </wtl>
// The phone page of Web Control, run as it is shipped: the page Orca serves on the home network
// and the page the relay serves, each in a made-up browser (jsdom) against a made-up Pod. What
// is held here is what the page says and when: nothing about the Pod is claimed without the
// Pod's answer, a second press is not a second request, a failure leaves nothing false or
// stale on show, and text from outside the page stays text.
//
// The clock is the test's own, so a wait of twelve seconds takes no time and happens exactly.
// Nothing here is a real Pod, a real phone or a real network.
//
// Plain JavaScript on purpose: it uses Node's own modules, and the type check of the interface
// has no types for those.
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { JSDOM, VirtualConsole } from "jsdom";
import { describe, expect, it } from "vitest";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const homePage = readFileSync(resolve(root, "crates/app/src/webcontrol.html"), "utf8");
const relaySource = readFileSync(resolve(root, "services/reports/src/control.js"), "utf8");

/** The relay keeps its page in a template literal. What a phone is sent is that literal as
 *  JavaScript reads it, which is not the text in the file: an escape is read on the way. */
function relayPage() {
  const from = relaySource.indexOf("const PAGE = `") + "const PAGE = ".length;
  const to = relaySource.indexOf("`;", from) + 1;
  return new Function(`return ${relaySource.slice(from, to)};`)();
}

const PAGES = [
  { name: "the home-network page", kind: "home", html: homePage, patience: 12_000 },
  { name: "the relay's page", kind: "relay", html: relayPage(), patience: 15_000 },
];

const flush = async () => {
  for (let turn = 0; turn < 25; turn += 1) await Promise.resolve();
};

/** A clock the test moves. Timers run in the order of their times, and what they start is
 *  given its turn before the next one runs. */
function clock() {
  let now = 0;
  let ids = 0;
  const timers = new Map();
  return {
    set(run, ms = 0) {
      ids += 1;
      timers.set(ids, { at: now + Math.max(0, Number(ms) || 0), run });
      return ids;
    },
    clear(id) {
      timers.delete(id);
    },
    async advance(ms) {
      const end = now + ms;
      for (;;) {
        await flush();
        let due = null;
        for (const [id, timer] of timers) {
          if (timer.at <= end && (due === null || timer.at < due.timer.at)) due = { id, timer };
        }
        if (due === null) break;
        timers.delete(due.id);
        now = due.timer.at;
        due.timer.run();
      }
      now = end;
      await flush();
    },
  };
}

let made = 0;
function item(title, artists = ["Stillwater"], artwork = "https://covers.example/a.jpg") {
  made += 1;
  return {
    id: `00000000-0000-4000-8000-${String(made).padStart(12, "0")}`,
    track: { title, artists, artwork, duration_ms: 200_000 },
  };
}
function hit(title, id = title) {
  const track = {
    title,
    artists: ["Halcyon"],
    duration_ms: 180_000,
    artwork: "https://covers.example/h.jpg",
    refs: [{ provider: "spotify", id }],
  };
  return { title, artists: track.artists, track };
}

/** A made-up Pod on a made-up computer. It answers as Orca's host does, and a test can make
 *  an answer wait, go missing, or come from before a change. */
class Host {
  constructor() {
    this.current = item("Now playing");
    this.upcoming = [item("Blue hour"), item("Low tide"), item("Night drive")];
    this.total = null;
    this.playing = true;
    this.repeat = "off";
    this.hits = { blue: [hit("Blue hour"), hit("Blue in green")], night: [hit("Night drive")] };
    this.shelves = {
      signed_in: true,
      shelves: [{ kind: "liked", id: "", name: "Liked Songs", by: null, count: null, artwork: null }],
    };
    this.pages = {};
    this.refuse = {};
    /** What this side may do, as a guest's Orca sends it. A host's state leaves it out. */
    this.may = null;
    /** What the Pod says the Balance button does: "yes", or why not. A state without it is an older Orca's. */
    this.balance = undefined;
    this.requests = [];
    this.plans = {};
    this.held = [];
  }

  state() {
    return {
      ...(this.may === null ? {} : { may: this.may }),
      ...(this.balance === undefined ? {} : { balance: this.balance }),
      position_ms: 50_000,
      playback: { timeline: { state: this.playing ? "playing" : "paused" } },
      queue: {
        repeat: this.repeat,
        current: this.current,
        upcoming: this.upcoming,
        upcoming_total: this.total ?? this.upcoming.length,
      },
    };
  }

  answer(kind, payload) {
    if (kind === "state") return this.broken ?? this.state();
    if (kind === "search") {
      if (this.searchError) return { hits: [], error: true };
      return { hits: this.hits[String(payload.q).trim()] ?? [] };
    }
    if (kind === "library") return this.shelves;
    if (kind === "shelf") return this.pages[`${payload.id}:${payload.from ?? ""}`] ?? { hits: [] };
    const command = payload;
    if (this.refuse[command.do]) return { ok: false, why: this.refuse[command.do] };
    if (command.do === "add") this.upcoming = [...this.upcoming, item(command.track.title)];
    if (command.do === "remove") {
      if (!this.upcoming.some((row) => row.id === command.item)) return { ok: false, why: "item" };
      this.upcoming = this.upcoming.filter((row) => row.id !== command.item);
    }
    if (command.do === "jump") {
      const at = this.upcoming.findIndex((row) => row.id === command.item);
      if (at < 0) return { ok: false, why: "item" };
      this.current = this.upcoming[at];
      this.upcoming = this.upcoming.slice(at + 1);
    }
    if (command.do === "play") this.playing = true;
    if (command.do === "pause") this.playing = false;
    if (command.do === "repeat") this.repeat = command.mode;
    if (command.do === "clear") this.upcoming = [];
    return { ok: true };
  }

  /** What becomes of the next requests of a kind: "hold" keeps one until the test lets it go,
   *  "lose" carries it out and drops the answer, "drop" drops it before it is carried out. */
  plan(kind, ...what) {
    this.plans[kind] = [...(this.plans[kind] ?? []), ...what];
  }

  ask(kind, payload, signal) {
    this.requests.push({ kind, payload });
    const plan = this.plans[kind]?.shift();
    const lost = () => new TypeError("Failed to fetch");
    if (plan === "lose") {
      this.answer(kind, payload);
      return Promise.reject(lost());
    }
    if (plan === "drop") return Promise.reject(lost());
    if (plan === "hold" || plan === "hold-stale") {
      const before = plan === "hold-stale" ? structuredClone(this.answer(kind, payload)) : null;
      return new Promise((done, failed) => {
        signal?.addEventListener("abort", () => failed(new Error("aborted")));
        this.held.push({
          kind,
          payload,
          answer: () => done(before ?? this.answer(kind, payload)),
          lose: () => failed(lost()),
        });
      });
    }
    return Promise.resolve(this.answer(kind, payload));
  }

  sent(kind, what) {
    return this.requests.filter(
      (request) => request.kind === kind && (what === undefined || request.payload?.do === what),
    );
  }
}

/** The two ways a phone reaches the Pod, as the pages use them. */
function fetchFor(kind, host) {
  const ok = (value) => ({ status: 200, json: async () => value });
  if (kind === "home") {
    return (address, options = {}) => {
      const url = new URL(address, "http://home.test:5123");
      const query = Object.fromEntries(url.searchParams);
      const path = url.pathname.slice(1);
      const payload =
        path === "command" ? JSON.parse(options.body) : path === "shelf" ? { ...query, from: query.from ?? null } : query;
      return host.ask(path, payload, options.signal).then(ok);
    };
  }
  return (address, options = {}) => {
    const call = JSON.parse(options.body);
    return host.ask(call.kind, call.payload ?? {}, options.signal).then((result) => ok({ result }));
  };
}

async function open(page, host, opened = true) {
  const time = clock();
  const errors = [];
  const virtualConsole = new VirtualConsole();
  virtualConsole.on("jsdomError", (error) => errors.push(error));
  const fragment = opened ? "#t=token" : "";
  const dom = new JSDOM(page.html, {
    runScripts: "dangerously",
    pretendToBeVisual: true,
    virtualConsole,
    url:
      page.kind === "home"
        ? `http://home.test:5123/${fragment}`
        : `https://relay.example/control/room${fragment}`,
    beforeParse(window) {
      window.setTimeout = time.set;
      window.clearTimeout = time.clear;
      window.confirm = () => true;
      window.fetch = fetchFor(page.kind, host);
    },
  });
  const { document } = dom.window;
  await time.advance(0);
  const $ = (selector) => document.querySelector(selector);
  const all = (selector) => [...document.querySelectorAll(selector)];
  return {
    document,
    time,
    errors,
    $,
    all,
    rows: () => all("#queue .item"),
    titles: () => all("#queue .item .t").map((node) => node.textContent),
    toast: () => $(".toast.show")?.textContent ?? "",
    async type(text) {
      const field = $("#search");
      field.value = text;
      field.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
      await time.advance(140);
    },
    results: () => all("#results .result"),
    addOf: (title) => all("#results .result, #libbody .result").find((row) => row.querySelector(".t").textContent === title),
  };
}

describe.each(PAGES)("$name", (page) => {
  it("opens, runs its script without a fault and shows the Pod", async () => {
    const host = new Host();
    const phone = await open(page, host);
    expect(phone.errors).toEqual([]);
    expect(phone.$("#title").textContent).toBe("Now playing");
    expect(phone.titles()).toEqual(["Blue hour", "Low tide", "Night drive"]);
    expect(phone.$("#queue h2").textContent).toBe("Up next (3)");
    expect(phone.$("#play").getAttribute("aria-label")).toBe("Pause");
    expect(phone.$("#lib").hidden).toBe(true);
    expect(phone.$("#searchretry").hidden).toBe(true);
  });

  it("says how to open it when it was opened without the code", async () => {
    const phone = await open(page, new Host(), false);
    expect(phone.$(".lost").textContent).toMatch(/QR code in Orca/);
    expect(phone.errors).toEqual([]);
  });

  describe("adding a track", () => {
    it("says Added on the Pod's yes and at no other time", async () => {
      const host = new Host();
      const phone = await open(page, host);
      await phone.type("blue");
      const row = phone.addOf("Blue in green");
      const button = row.querySelector("button");
      host.plan("command", "hold");
      button.click();
      await phone.time.advance(100);
      expect(button.textContent).toBe("Add");
      expect(button.getAttribute("aria-busy")).toBe("true");
      await phone.time.advance(100);
      expect(button.textContent).toBe("Adding\u2026");
      // Somebody else adds the same song while this request has no answer.
      host.upcoming = [...host.upcoming, item("Blue in green")];
      await phone.time.advance(3000);
      expect(phone.titles()).toContain("Blue in green");
      expect(button.textContent).toBe("Adding\u2026");
      // The answer to this request never comes.
      host.held.shift().lose();
      await phone.time.advance(0);
      expect(button.textContent).toBe("Add");
      expect(row.querySelector(".outcome").textContent).toBe("No response. Check the queue before retrying.");
      // The song stands in the queue, and that is not this request's doing: nothing turns
      // the line into a success, now or later.
      await phone.time.advance(10_000);
      expect(button.textContent).toBe("Add");
      expect(row.querySelector(".outcome").textContent).toBe("No response. Check the queue before retrying.");
      const shown = [...phone.all("button"), ...phone.all(".outcome, .toast, #live")];
      expect(shown.map((node) => node.textContent).join(" | ")).not.toContain("Added");

      // The Pod's yes, and only that, says Added.
      button.click();
      await phone.time.advance(0);
      expect(button.textContent).toBe("Added");
      expect(row.querySelector(".outcome").textContent).toBe("");
      expect(phone.$("#live").textContent).toBe("Added Blue in green");
    });

    it("takes one press as one add: not while it waits, and not while it says Added", async () => {
      const host = new Host();
      const phone = await open(page, host);
      await phone.type("blue");
      const button = phone.addOf("Blue in green").querySelector("button");
      host.plan("command", "hold");
      button.click();
      button.click();
      button.click();
      await phone.time.advance(50);
      expect(host.sent("command", "add")).toHaveLength(1);
      host.held.shift().answer();
      await phone.time.advance(0);
      expect(button.textContent).toBe("Added");
      expect(button.getAttribute("aria-disabled")).toBe("true");
      // The review's case: a tap on the button while it says Added.
      button.click();
      await phone.time.advance(1500);
      button.click();
      await phone.time.advance(50);
      expect(host.sent("command", "add")).toHaveLength(1);
      expect(host.upcoming.filter((row) => row.track.title === "Blue in green")).toHaveLength(1);
      // After that the button is an Add again, and a press is a new add.
      await phone.time.advance(100);
      expect(button.textContent).toBe("Add");
      expect(button.hasAttribute("aria-disabled")).toBe(false);
      button.click();
      await phone.time.advance(0);
      expect(host.sent("command", "add")).toHaveLength(2);
    });

    it("says that a refused add was not added, and why", async () => {
      const host = new Host();
      host.refuse.add = "full";
      const phone = await open(page, host);
      await phone.type("blue");
      const row = phone.addOf("Blue hour");
      row.querySelector("button").click();
      await phone.time.advance(0);
      expect(row.querySelector("button").textContent).toBe("Add");
      expect(row.querySelector(".outcome").textContent).toBe("Not added. The queue is full.");
      expect(host.upcoming).toHaveLength(3);
      host.refuse.add = "refused";
      row.querySelector("button").click();
      await phone.time.advance(0);
      expect(row.querySelector(".outcome").textContent).toBe("Not added. The Pod didn't accept that.");
    });

    it("gives up by itself when no answer comes, and claims nothing", async () => {
      const host = new Host();
      const phone = await open(page, host);
      await phone.type("night");
      const row = phone.addOf("Night drive");
      host.plan("command", "hold");
      row.querySelector("button").click();
      await phone.time.advance(page.patience - 100);
      expect(row.querySelector("button").textContent).toBe("Adding\u2026");
      await phone.time.advance(200);
      expect(row.querySelector("button").textContent).toBe("Add");
      expect(row.querySelector(".outcome").textContent).toBe("No response. Check the queue before retrying.");
    });

    it("keeps what became of an add when its row is built again, and tells it when the row is gone", async () => {
      const host = new Host();
      const phone = await open(page, host);
      await phone.type("blue");
      host.plan("command", "drop");
      phone.addOf("Blue in green").querySelector("button").click();
      await phone.time.advance(0);
      // The same search again builds new rows. The line is still with its track.
      await phone.type("night");
      await phone.type("blue");
      expect(phone.addOf("Blue in green").querySelector(".outcome").textContent).toBe(
        "No response. Check the queue before retrying.",
      );
      // An add on its way when its row leaves the page: the refusal is still told.
      host.refuse.add = "refused";
      host.plan("command", "hold");
      phone.addOf("Blue hour").querySelector("button").click();
      await phone.type("night");
      host.held.shift().answer();
      await phone.time.advance(0);
      expect(phone.toast()).toBe("Blue hour wasn't added. The Pod didn't accept that.");
    });
  });

  describe("searching", () => {
    it("empties the list when a search fails, keeps the text and offers to try again", async () => {
      const host = new Host();
      const phone = await open(page, host);
      await phone.type("blue");
      expect(phone.results()).toHaveLength(2);

      // The review's case: the next search does not reach Orca at all.
      host.plan("search", "drop");
      await phone.type("night");
      expect(phone.results()).toHaveLength(0);
      expect(phone.$("#search").value).toBe("night");
      expect(phone.$("#searchsaid").textContent).toMatch(/^Couldn't reach Orca\. /);
      expect(phone.$("#searchretry").hidden).toBe(false);

      phone.$("#searchretry").click();
      await phone.time.advance(0);
      expect(phone.results().map((row) => row.querySelector(".t").textContent)).toEqual(["Night drive"]);
      expect(phone.$("#searchsaid").textContent).toBe("");
      expect(phone.$("#searchretry").hidden).toBe(true);

      // The other failure: Orca answered that the search itself failed.
      host.searchError = true;
      await phone.type("blue");
      expect(phone.results()).toHaveLength(0);
      expect(phone.$("#searchsaid").textContent).toBe(
        "Search failed. Check that your music app is open on the computer.",
      );
      expect(phone.$("#searchretry").hidden).toBe(false);
    });

    it("tells a search that found nothing from one that failed", async () => {
      const phone = await open(page, new Host());
      await phone.type("zzz");
      expect(phone.$("#searchsaid").textContent).toBe("No tracks found.");
      expect(phone.$("#searchretry").hidden).toBe(true);
    });

    it("takes no press on the results of another text than the one in the field", async () => {
      const host = new Host();
      const phone = await open(page, host);
      await phone.type("blue");
      const old = phone.addOf("Blue hour").querySelector("button");
      host.plan("search", "hold");
      const field = phone.$("#search");
      field.value = "night";
      field.dispatchEvent(new phone.document.defaultView.Event("input", { bubbles: true }));
      // From the first key on, before the search has even been sent.
      expect(phone.$("#results").classList.contains("stale")).toBe(true);
      old.click();
      await phone.time.advance(500);
      old.click();
      await phone.time.advance(0);
      expect(host.sent("command", "add")).toHaveLength(0);
      host.held.shift().answer();
      await phone.time.advance(0);
      expect(phone.$("#results").classList.contains("stale")).toBe(false);
      phone.addOf("Night drive").querySelector("button").click();
      await phone.time.advance(0);
      expect(host.sent("command", "add")).toHaveLength(1);
    });
  });

  describe("the queue", () => {
    it("shows every track, and says so when the Pod sent a part", async () => {
      const host = new Host();
      host.upcoming = Array.from({ length: 120 }, (_, at) => item(`Track ${at + 1}`));
      const phone = await open(page, host);
      expect(phone.rows()).toHaveLength(120);
      expect(phone.$("#queue h2").textContent).toBe("Up next (120)");
      expect(phone.titles().at(-1)).toBe("Track 120");
      expect(phone.$("#queue .dim")).toBeNull();
      host.total = 500;
      await phone.time.advance(1000);
      expect(phone.$("#queue h2").textContent).toBe("Up next (500)");
      expect(phone.$("#queue .dim").textContent).toBe("Showing the first 120 of 500 tracks.");
    });

    it("keeps a title as text, whatever is in it", async () => {
      const host = new Host();
      const quoted = 'He said "hi" and left';
      const breaking = '" onfocus="window.hacked = 1" x="';
      const markup = "<img src=x onerror=\"window.hacked = 1\"><b>bold</b>";
      host.upcoming = [item(quoted), item(breaking), item(markup)];
      host.current = item(markup);
      host.hits.blue = [hit(breaking), hit(markup)];
      host.shelves.shelves = [{ kind: "playlist", id: "p", name: markup, by: breaking, count: 2, artwork: null }];
      const phone = await open(page, host);
      await phone.type("blue");
      phone.$("#libbtn").click();
      await phone.time.advance(0);

      expect(phone.titles()).toEqual([quoted, breaking, markup]);
      const jumps = phone.all("#queue .jump");
      expect(jumps.map((button) => button.getAttribute("aria-label"))).toEqual([
        `Play ${quoted} now`,
        `Play ${breaking} now`,
        `Play ${markup} now`,
      ]);
      expect(phone.all("#queue .rm").map((button) => button.getAttribute("aria-label"))).toEqual([
        `Remove ${quoted}`,
        `Remove ${breaking}`,
        `Remove ${markup}`,
      ]);
      // No attribute came from a title, no element was made of one, and nothing ran.
      for (const button of phone.all("button")) {
        const names = button.getAttributeNames().filter((name) => name.startsWith("on") || name === "x");
        expect(names).toEqual([]);
      }
      expect(phone.all("b")).toHaveLength(0);
      expect(phone.all("img").filter((img) => img.getAttribute("src") === "x")).toHaveLength(0);
      expect(phone.document.defaultView.hacked).toBeUndefined();
      expect(phone.$("#title").textContent).toBe(markup);
      expect(phone.results().map((row) => row.querySelector(".t").textContent)).toEqual([breaking, markup]);
      expect(phone.results()[0].querySelector("button").getAttribute("aria-label")).toBe(`Add ${breaking}`);
      expect(phone.$("#libbody .shelf .t").textContent).toBe(markup);
      expect(phone.$("#libbody .shelf .a").textContent).toBe(breaking);
      expect(phone.errors).toEqual([]);
    });

    it("sends one remove for a row, and takes no press on it until the row is gone", async () => {
      const host = new Host();
      const phone = await open(page, host);
      const [first] = phone.rows();
      const remove = first.querySelector(".rm");
      host.plan("command", "hold");
      remove.click();
      remove.click();
      first.querySelector(".jump").click();
      await phone.time.advance(100);
      expect(host.requests.filter((request) => request.kind === "command")).toHaveLength(1);
      expect(remove.getAttribute("aria-disabled")).toBe("true");
      // The Pod agreed, and the state that shows it is still on its way.
      host.plan("state", "hold-stale");
      await phone.time.advance(1000);
      host.held.find((request) => request.kind === "command").answer();
      await phone.time.advance(0);
      remove.click();
      await phone.time.advance(0);
      expect(host.sent("command", "remove")).toHaveLength(1);
      expect(phone.toast()).toBe("");
      // The state arrives: the row leaves, and its neighbours were never touched.
      host.held.find((request) => request.kind === "state").answer();
      await phone.time.advance(1000);
      expect(phone.titles()).toEqual(["Low tide", "Night drive"]);
      expect(host.upcoming.map((row) => row.track.title)).toEqual(["Low tide", "Night drive"]);
    });

    it("gives a row back when its remove was refused or got no answer", async () => {
      const host = new Host();
      const phone = await open(page, host);
      const remove = phone.rows()[1].querySelector(".rm");
      host.refuse.remove = "refused";
      remove.click();
      await phone.time.advance(0);
      expect(phone.toast()).toBe("The Pod didn't accept that.");
      expect(remove.hasAttribute("aria-disabled")).toBe(false);
      host.refuse = {};
      host.plan("command", "drop");
      remove.click();
      await phone.time.advance(0);
      expect(phone.toast()).toBe("No response. Check the queue before retrying.");
      expect(remove.hasAttribute("aria-disabled")).toBe(false);
      expect(phone.titles()).toEqual(["Blue hour", "Low tide", "Night drive"]);
    });

    it("keeps the rows it has, and the focus, when another row arrives", async () => {
      const host = new Host();
      const phone = await open(page, host);
      const before = phone.rows();
      before[1].querySelector(".jump").focus();
      host.upcoming = [item("Paper lanterns"), ...host.upcoming];
      await phone.time.advance(1000);
      const after = phone.rows();
      expect(after).toHaveLength(4);
      expect(after.slice(1)).toEqual(before);
      expect(after[0].classList.contains("new")).toBe(true);
      expect(phone.document.activeElement).toBe(before[1].querySelector(".jump"));
    });
  });

  describe("the controls", () => {
    it("sends nothing for what the host has locked for a guest, and says which lock", async () => {
      const host = new Host();
      host.may = { queue: true, playback: false };
      const phone = await open(page, host);
      expect(phone.$("#locks").textContent).toBe("The host has locked playback.");
      expect(phone.$("#play").getAttribute("aria-disabled")).toBe("true");
      expect(phone.$("#clear").hasAttribute("aria-disabled")).toBe(false);
      const before = phone.$("#play").getAttribute("aria-label");
      phone.$("#play").click();
      phone.$("#next").click();
      phone.$(".jump").click();
      await phone.time.advance(0);
      expect(host.sent("command")).toHaveLength(0);
      expect(phone.$("#play").getAttribute("aria-label")).toBe(before);
      expect(phone.toast()).toBe("The host has locked playback.");
      // The queue is open to this guest: a remove still goes out.
      phone.$(".rm").click();
      await phone.time.advance(0);
      expect(host.sent("command", "remove")).toHaveLength(1);

      // The host turns it round: playback open, the queue locked.
      host.may = { queue: false, playback: true };
      await phone.time.advance(3000);
      expect(phone.$("#locks").textContent).toBe("The host has locked the queue.");
      expect(phone.$("#play").hasAttribute("aria-disabled")).toBe(false);
      phone.$("#shuffle").click();
      await phone.time.advance(0);
      expect(host.sent("command", "shuffle")).toHaveLength(0);
      phone.$("#play").click();
      await phone.time.advance(0);
      expect(host.sent("command").filter((r) => r.payload.do === "play" || r.payload.do === "pause")).toHaveLength(1);

      // Both locks, and then none: a host's state says nothing about locks.
      host.may = { queue: false, playback: false };
      await phone.time.advance(3000);
      expect(phone.$("#locks").textContent).toBe("The host has locked the queue and playback.");
      host.may = null;
      await phone.time.advance(3000);
      expect(phone.$("#locks").textContent).toBe("");
      expect(phone.$("#prev").hasAttribute("aria-disabled")).toBe(false);
    });

    it("balances the queue with one command, and says why when there is nothing to do", async () => {
      const host = new Host();
      host.balance = "yes";
      const phone = await open(page, host);
      expect(phone.$("#balance").textContent).toBe("Balance");
      expect(phone.$("#balance").hasAttribute("aria-disabled")).toBe(false);
      phone.$("#balance").click();
      await phone.time.advance(0);
      expect(host.sent("command", "balance")).toHaveLength(1);

      // Balanced already, one person, an older host's Orca: the button says why and sends nothing.
      for (const [why, words] of [
        ["balanced", "Everyone already has equal turns."],
        ["one_person", "Only one person has added tracks."],
        ["old_host", "The host's Orca is too old to balance the queue."],
      ]) {
        host.balance = why;
        await phone.time.advance(3000);
        expect(phone.$("#balance").getAttribute("aria-disabled")).toBe("true");
        expect(phone.$("#balance").title).toBe(words);
        phone.$("#balance").click();
        await phone.time.advance(0);
        expect(phone.toast()).toBe(words);
      }
      expect(host.sent("command", "balance")).toHaveLength(1);

      // Back to something to do.
      host.balance = "yes";
      await phone.time.advance(3000);
      expect(phone.$("#balance").hasAttribute("aria-disabled")).toBe(false);
    });

    it("sends no balance while the host has locked the queue", async () => {
      const host = new Host();
      host.may = { queue: false, playback: true };
      host.balance = "yes";
      const phone = await open(page, host);
      expect(phone.$("#balance").getAttribute("aria-disabled")).toBe("true");
      phone.$("#balance").click();
      await phone.time.advance(0);
      expect(host.sent("command", "balance")).toHaveLength(0);
      expect(phone.toast()).toBe("The host has locked the queue.");
      host.may = { queue: true, playback: true };
      await phone.time.advance(3000);
      expect(phone.$("#balance").hasAttribute("aria-disabled")).toBe(false);
    });

    it("does not send an add while the host has locked the queue, and says so beside the button", async () => {
      const host = new Host();
      host.may = { queue: false, playback: true };
      const phone = await open(page, host);
      await phone.type("blue");
      const row = phone.addOf("Blue hour");
      const add = row.querySelector("button");
      add.click();
      await phone.time.advance(0);
      expect(host.sent("command", "add")).toHaveLength(0);
      expect(add.textContent).toBe("Add");
      expect(row.textContent).toContain("The host has locked the queue.");
    });

    it("says that the host did not allow it when the Pod answers so", async () => {
      const host = new Host();
      host.refuse.next = "not_allowed";
      const phone = await open(page, host);
      phone.$("#next").click();
      await phone.time.advance(0);
      expect(phone.toast()).toBe("The host didn't allow that.");
    });

    it("does not flip the play button back and forth while its press has no answer", async () => {
      const host = new Host();
      host.playing = false;
      const phone = await open(page, host);
      const play = phone.$("#play");
      expect(play.getAttribute("aria-label")).toBe("Play");
      host.plan("command", "hold");
      play.click();
      expect(play.getAttribute("aria-label")).toBe("Pause");
      expect(play.getAttribute("aria-busy")).toBe("true");
      // States come in that still say the Pod is paused.
      await phone.time.advance(3000);
      expect(play.getAttribute("aria-label")).toBe("Pause");
      play.click();
      await phone.time.advance(0);
      expect(host.sent("command", "play")).toHaveLength(1);
      host.held.shift().answer();
      await phone.time.advance(0);
      expect(play.getAttribute("aria-label")).toBe("Pause");
      expect(play.hasAttribute("aria-busy")).toBe(false);
    });

    it("puts the play button back when the Pod refused or did not answer", async () => {
      const host = new Host();
      host.playing = false;
      host.refuse.play = "refused";
      const phone = await open(page, host);
      const play = phone.$("#play");
      play.click();
      await phone.time.advance(0);
      expect(play.getAttribute("aria-label")).toBe("Play");
      expect(phone.toast()).toBe("The Pod didn't accept that.");
      host.refuse = {};
      host.plan("command", "drop");
      play.click();
      await phone.time.advance(0);
      expect(play.getAttribute("aria-label")).toBe("Play");
      expect(phone.toast()).toBe("No response from Orca.");
    });

    it("does not say that Orca is gone because one command got no answer", async () => {
      const host = new Host();
      const phone = await open(page, host);
      host.plan("command", "drop");
      phone.$("#next").click();
      await phone.time.advance(0);
      expect(phone.toast()).toBe("No response from Orca.");
      expect(phone.document.body.classList.contains("off")).toBe(false);
      await phone.time.advance(1000);
      expect(phone.toast()).not.toBe("Connected again");
    });

    it("says that Orca is gone when the state stops coming, and that it is back", async () => {
      const host = new Host();
      const phone = await open(page, host);
      host.plan("state", "drop");
      await phone.time.advance(1000);
      expect(phone.document.body.classList.contains("off")).toBe(true);
      expect(phone.toast()).toMatch(/^Orca isn't answering\. /);
      await phone.time.advance(1000);
      expect(phone.document.body.classList.contains("off")).toBe(false);
      expect(phone.toast()).toBe("Connected again");
    });

    it("shows a change the Pod agreed to at once, not the state from before it", async () => {
      const host = new Host();
      const phone = await open(page, host);
      // A state is on its way, read before the change.
      host.plan("state", "hold-stale");
      await phone.time.advance(1000);
      phone.$("#repeat").click();
      await phone.time.advance(0);
      expect(host.repeat).toBe("track");
      host.held.shift().answer();
      await phone.time.advance(0);
      expect(phone.$("#repeat").textContent).toBe("Repeat: track");
    });

    it("goes on asking after a state it could not draw", async () => {
      const host = new Host();
      const phone = await open(page, host);
      host.broken = { queue: { upcoming: "not a list", current: null } };
      await phone.time.advance(1000);
      const asked = host.sent("state").length;
      await phone.time.advance(2000);
      expect(host.sent("state").length).toBeGreaterThan(asked);
      expect(phone.toast()).toBe("This page stopped updating. Reload it.");
      host.broken = null;
      host.upcoming = [item("Overpass")];
      await phone.time.advance(1000);
      expect(phone.titles()).toEqual(["Overpass"]);
    });
  });

  describe("the library", () => {
    it("does not show a part of the library as all of it", async () => {
      const host = new Host();
      host.shelves.more = true;
      const phone = await open(page, host);
      phone.$("#libbtn").click();
      await phone.time.advance(0);
      expect(phone.$("#libbody").textContent).toContain(
        "Your library has more playlists and albums than are shown here.",
      );
      phone.$("#libbtn").click();
      host.shelves = { ...host.shelves, more: false, failed: true };
      phone.$("#libbtn").click();
      await phone.time.advance(0);
      expect(phone.$("#libbody").textContent).toContain("Some of your library didn't load.");
    });

    it("reads a long list a page at a time", async () => {
      const host = new Host();
      host.pages[":"] = { hits: [hit("One"), hit("Two")], next: "page-2" };
      host.pages[":page-2"] = { hits: [hit("Three")], next: null };
      const phone = await open(page, host);
      phone.$("#libbtn").click();
      await phone.time.advance(0);
      phone.$("#libbody .shelf").click();
      await phone.time.advance(0);
      const titles = () => phone.all("#libbody .result .t").map((node) => node.textContent);
      expect(titles()).toEqual(["One", "Two"]);
      const more = phone.$("#libbody .more");
      expect(more.textContent).toBe("Show more");
      more.click();
      more.click();
      await phone.time.advance(0);
      expect(titles()).toEqual(["One", "Two", "Three"]);
      expect(phone.$("#libbody .more")).toBeNull();
      expect(host.sent("shelf").map((request) => request.payload.from)).toEqual([null, "page-2"]);
    });
  });
});

describe("covers", () => {
  it("are asked of nobody on the home network", async () => {
    const phone = await open(PAGES[0], new Host());
    await phone.type("blue");
    expect(phone.all("img")).toHaveLength(0);
  });

  it("are shown through the relay, without a referrer", async () => {
    const phone = await open(PAGES[1], new Host());
    const covers = phone.all("#queue img");
    expect(covers).toHaveLength(3);
    expect(covers[0].getAttribute("src")).toBe("https://covers.example/a.jpg");
    expect(covers[0].referrerPolicy).toBe("no-referrer");
  });
});
