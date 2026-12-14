// <wtl> project: orca | file: scripts/probes/webcontrol-page.js | author: watchthelight </wtl>
// Drives the two phone pages of Web Control in a browser against scripts/probes/webcontrol-mock.mjs
// and returns what each page did. The pages are sent under the policies Orca and the relay send
// them under, so this is where a browser holds them to those: that the one script runs, that a
// handler written into markup does not, and that a title stays text. It taps as a finger does
// (a phone-sized page with touch), reads the names a screen reader would be given, and looks
// at a queue of five hundred tracks.
//
// What the pages say and when is held by apps/desktop/src/webcontrol-page.test.js on every
// commit. This adds what only a browser shows. Run through the Playwright MCP tool
// (browser_run_code_unsafe with this file) with the mock on port 8765. The Pod is made up:
// every result is Passed simulation. No real phone, no real touch screen, no screen reader.
async (page) => {
  const BASE = "http://127.0.0.1:8765";
  const browser = page.context().browser();
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 3,
    hasTouch: true,
    isMobile: true,
  });
  const phone = await context.newPage();
  const mock = (body) => phone.request.post(`${BASE}/mock`, { data: body }).then((answer) => answer.json());
  const calm = { lag: 0, refuse: [], lose: [], cut: [], down: false, pod: true, total: null, queue: 4 };

  async function drive(path) {
    const out = {};
    await mock(calm);
    const faults = [];
    phone.removeAllListeners("pageerror");
    phone.on("pageerror", (error) => faults.push(String(error)));
    // From an empty page, so that an address that differs only after the # loads anew.
    await phone.goto("about:blank");
    await phone.goto(`${BASE}${path}#t=test`);
    await phone.waitForSelector(".item");
    await phone.evaluate(() => {
      window.__refused = [];
      document.addEventListener("securitypolicyviolation", (event) => {
        window.__refused.push(`${event.violatedDirective} ${event.blockedURI}`);
      });
    });
    await phone.waitForTimeout(400);
    const queued = () => phone.locator(".item").count();
    const add = phone.locator("#results .result button").first();
    const said = phone.locator("#results .result .outcome").first();

    out.policy = await phone.evaluate(async () => {
      const policy = (await fetch(location.pathname, { cache: "no-store" })).headers.get("content-security-policy");
      return { script: policy.split(";").find((part) => part.includes("script-src")).trim().replace(/nonce-[\w-]+/, "nonce-(fresh)") };
    });

    // A handler written into markup is a script without the nonce. The browser must refuse it.
    // The page writes none. This one is put in by the test, to see the refusal happen.
    await phone.evaluate(() => {
      document.body.insertAdjacentHTML("beforeend", '<img id="probe" src="data:," onerror="window.ranHandler = 1">');
    });
    await phone.waitForTimeout(300);
    out.handlerInMarkup = await phone.evaluate(() => {
      document.getElementById("probe")?.remove();
      const refusedBy = window.__refused.filter((line) => line.startsWith("script-src")).map((line) => line.split(" ")[0]);
      // What the test put in is forgotten, so that what is counted below is the page's own.
      window.__refused = [];
      return { ran: window.ranHandler === 1, refusedBy };
    });

    // A title with a quotation mark, a handler and markup in it: in the queue and in a search.
    await mock({ hostile: true });
    await phone.waitForTimeout(1300);
    await phone.fill("#search", "hostile");
    await phone.waitForSelector("#results .result");
    out.hostileTitle = await phone.evaluate(() => {
      const row = document.querySelector(".item");
      const title = row.querySelector(".t").textContent;
      const jump = row.querySelector(".jump");
      return {
        shownAsText: title,
        playButtonNamed: jump.getAttribute("aria-label") === `Play ${title} now`,
        removeButtonNamed: row.querySelector(".rm").getAttribute("aria-label") === `Remove ${title}`,
        attributesOfThePlayButton: jump.getAttributeNames().sort(),
        elementsMadeOfIt: row.querySelectorAll(".t *").length + document.querySelectorAll("#results .t *").length,
        searchRowNamed: document.querySelector("#results .result button").getAttribute("aria-label") === `Add ${title}`,
        anythingRan: window.hacked !== undefined,
      };
    });
    await phone.fill("#search", "");
    await mock({ queue: 4 });
    await phone.waitForTimeout(1300);

    // A search result is added while the Pod answers slowly. Taps, as a finger makes them.
    await mock({ lag: 700 });
    await phone.fill("#search", "tide");
    await phone.waitForSelector("#results .result button", { timeout: 5000 });
    let rows = await queued();
    await add.tap();
    await phone.waitForTimeout(80);
    out.slowAdd = { at80ms: await add.textContent() };
    await phone.waitForTimeout(350);
    out.slowAdd.at430ms = await add.textContent();
    await phone.waitForTimeout(500);
    out.slowAdd.afterTheAnswer = await add.textContent();
    // The review's case: taps on the button while it says "Added". They are made at the place
    // of the button, as a finger makes them: asked to tap the button itself, the driver waits
    // until the button takes presses again, and then it is not this case any more.
    const where = await add.boundingBox();
    await phone.touchscreen.tap(where.x + where.width / 2, where.y + where.height / 2);
    await phone.waitForTimeout(150);
    await phone.touchscreen.tap(where.x + where.width / 2, where.y + where.height / 2);
    await mock({ lag: 0 });
    await phone.waitForTimeout(2600);
    out.slowAdd.rowsAddedAfterThreeTaps = (await queued()) - rows;
    out.slowAdd.buttonAfterTheHold = await add.textContent();

    // The Pod refuses an add: nothing was added, and the row says so.
    await mock({ lag: 150, refuse: ["add"] });
    rows = await queued();
    await add.tap();
    await phone.waitForTimeout(60);
    const early = await add.textContent();
    await phone.waitForTimeout(1500);
    out.refusedAdd = {
      saidWhileWaiting: early,
      button: await add.textContent(),
      besideTheButton: await said.textContent(),
      rowsAdded: (await queued()) - rows,
    };

    // The Pod takes the add and the answer is lost. The row sends the listener to the queue
    // and claims nothing, also once the queue shows the track: somebody else may have added it.
    await mock({ lag: 0, refuse: [], lose: ["add"] });
    rows = await queued();
    await add.tap();
    await phone.waitForTimeout(400);
    out.lostAnswer = { button: await add.textContent(), besideTheButton: await said.textContent() };
    await phone.waitForTimeout(2500);
    out.lostAnswer.onceTheQueueShowsIt = {
      button: await add.textContent(),
      besideTheButton: await said.textContent(),
      rowsAdded: (await queued()) - rows,
    };
    await mock(calm);

    // A search that does not reach Orca while older results are on show.
    await phone.fill("#search", "blue");
    await phone.waitForTimeout(700);
    const older = await phone.locator("#results .result").count();
    await mock({ cut: ["search"] });
    await phone.fill("#search", "night");
    await phone.waitForTimeout(900);
    out.failedSearch = await phone.evaluate((older) => {
      const retry = document.getElementById("searchretry");
      const box = retry.getBoundingClientRect();
      return {
        olderResultsOnShowBefore: older,
        resultsOnShow: document.querySelectorAll("#results .result").length,
        said: document.getElementById("searchsaid").textContent,
        typedTextKept: document.getElementById("search").value,
        tryAgain: retry.hidden ? "hidden" : `${Math.round(box.width)}x${Math.round(box.height)}`,
      };
    }, older);
    await mock({ cut: [] });
    await phone.locator("#searchretry").tap();
    await phone.waitForTimeout(700);
    out.failedSearch.afterTryAgain = await phone.evaluate(() => ({
      results: Array.from(document.querySelectorAll("#results .t"), (node) => node.textContent),
      said: document.getElementById("searchsaid").textContent || "(nothing said)",
      tryAgainHidden: document.getElementById("searchretry").hidden,
      focusInTheField: document.activeElement === document.getElementById("search"),
    }));
    await phone.fill("#search", "fail");
    await phone.waitForTimeout(700);
    out.search = { failedOnTheComputer: await phone.locator("#searchsaid").textContent() };
    await phone.fill("#search", "zzzz");
    await phone.waitForTimeout(700);
    out.search.noMatches = await phone.locator("#searchsaid").textContent();
    await phone.fill("#search", "");

    // A long playlist, a page at a time.
    await phone.locator("#libbtn").tap();
    await phone.waitForSelector(".shelf");
    await phone.locator(".shelf").nth(1).tap();
    await phone.waitForSelector("#libbody .result button");
    const shelfRows = () => phone.locator("#libbody .result").count();
    out.library = { firstPage: await shelfRows(), more: await phone.locator("#libbody .more").textContent() };
    await phone.locator("#libbody .more").tap();
    await phone.waitForTimeout(500);
    out.library.afterShowMore = await shelfRows();
    await phone.locator("#libbody .more").tap();
    await phone.waitForTimeout(500);
    out.library.afterTheLastPage = { rows: await shelfRows(), moreOffered: (await phone.locator("#libbody .more").count()) > 0 };
    await phone.locator("#libbtn").tap();

    // Somebody else adds and moves while this page shows the queue.
    await phone.waitForTimeout(1200);
    await phone.evaluate(() => {
      window.__rows = Array.from(document.querySelectorAll(".item"));
      window.__started = 0;
      document.addEventListener("animationstart", (event) => {
        if (event.animationName === "rowin" && event.target.closest(".queue")) window.__started += 1;
      });
      document.querySelectorAll(".item .rm")[1].focus();
    });
    const focused = await phone.evaluate(() => document.activeElement.getAttribute("data-remove"));
    await mock({ other: "add" });
    await phone.waitForTimeout(1300);
    await mock({ other: "move" });
    await phone.waitForTimeout(1300);
    out.queueUnderChanges = await phone.evaluate((focused) => {
      const now = Array.from(document.querySelectorAll(".item"));
      return {
        rowsBefore: window.__rows.length,
        rowsNow: now.length,
        rowsKeptAsTheSameElements: window.__rows.filter((row) => now.includes(row)).length,
        entrancesPlayed: window.__started,
        focusStillOnTheSameButton: document.activeElement.getAttribute("data-remove") === focused,
      };
    }, focused);

    // Removing a row by three taps on the same spot: one row goes, not its neighbours too.
    await mock({ lag: 300 });
    const before = await phone.evaluate(() => Array.from(document.querySelectorAll(".item .t"), (node) => node.textContent));
    const spot = await phone.locator(".item .rm").first().boundingBox();
    await phone.touchscreen.tap(spot.x + spot.width / 2, spot.y + spot.height / 2);
    await phone.waitForTimeout(120);
    await phone.touchscreen.tap(spot.x + spot.width / 2, spot.y + spot.height / 2);
    await phone.waitForTimeout(500);
    await phone.touchscreen.tap(spot.x + spot.width / 2, spot.y + spot.height / 2);
    await mock({ lag: 0 });
    await phone.waitForTimeout(1800);
    const after = await phone.evaluate(() => Array.from(document.querySelectorAll(".item .t"), (node) => node.textContent));
    out.removeTappedThreeTimes = {
      rowsBefore: before.length,
      rowsAfter: after.length,
      gone: before.filter((title) => !after.includes(title)),
      toast: await phone.evaluate(() => document.querySelector(".toast.show")?.textContent ?? ""),
    };

    // Playing a row now and removing it: two targets, side by side, each with its own name.
    out.targets = await phone.evaluate(() => {
      const row = document.querySelector(".item");
      const jump = row.querySelector(".jump").getBoundingClientRect();
      const remove = row.querySelector(".rm").getBoundingClientRect();
      const playPause = document.querySelector("#play").getBoundingClientRect();
      return {
        removeIsInsideThePlayTarget: row.querySelector(".rm").closest("[data-jump]") !== null,
        remove: `${Math.round(remove.width)}x${Math.round(remove.height)}`,
        play: `${Math.round(jump.width)}x${Math.round(jump.height)}`,
        playPause: `${Math.round(playPause.width)}x${Math.round(playPause.height)}`,
      };
    });
    // What a screen reader is given for the first rows of the queue.
    out.namesForAScreenReader = (await phone.locator("#queue").ariaSnapshot()).split("\n").slice(0, 5);

    // The longest queue the Pod's rules allow, and a Pod that sent a part of its queue.
    await mock({ queue: 500 });
    const from = Date.now();
    await phone.waitForFunction(() => document.querySelectorAll(".item").length === 500, null, { timeout: 8000 });
    out.longQueue = await phone.evaluate((waited) => {
      const rows = document.querySelectorAll(".item");
      return {
        rows: rows.length,
        heading: document.querySelector("#queue h2").textContent,
        lastRow: rows[rows.length - 1].querySelector(".t").textContent,
        entrancesPlayed: document.querySelectorAll(".item.new").length,
        shownWithinMs: waited,
        pageHeightPx: document.documentElement.scrollHeight,
      };
    }, Date.now() - from);
    await mock({ queue: 120, total: 500 });
    await phone.waitForTimeout(1500);
    out.partOfAQueue = await phone.evaluate(() => ({
      rows: document.querySelectorAll(".item").length,
      heading: document.querySelector("#queue h2").textContent,
      said: document.querySelector("#queue .dim")?.textContent ?? "",
    }));
    await mock({ queue: 4, total: null });
    await phone.waitForTimeout(1300);

    // One command without an answer, with the state still coming: the page does not say that
    // Orca is gone.
    await mock({ cut: ["command"] });
    await phone.locator("#next").tap();
    await phone.waitForTimeout(700);
    out.oneLostCommand = await phone.evaluate(() => ({
      dimmed: document.body.classList.contains("off"),
      said: document.querySelector(".toast.show")?.textContent ?? "",
    }));
    await mock({ cut: [] });

    // The computer goes out of reach and comes back.
    await mock({ down: true });
    await phone.waitForTimeout(2600);
    out.outOfReach = await phone.evaluate(() => ({
      dimmed: document.body.classList.contains("off"),
      said: document.querySelector(".toast.show")?.textContent ?? "",
    }));
    await mock({ down: false });
    await phone.waitForTimeout(2600);
    out.backInReach = await phone.evaluate(() => ({
      dimmed: document.body.classList.contains("off"),
      said: document.querySelector(".toast")?.textContent ?? "",
    }));

    out.covers = await phone.evaluate(() => ({
      asked: document.querySelectorAll("img").length,
      shown: document.querySelectorAll("img.on").length,
    }));
    out.refusedByThePolicy = await phone.evaluate(() => window.__refused);
    out.libraryHiddenWhenClosed = await phone.evaluate(() => getComputedStyle(document.getElementById("lib")).display === "none");
    out.faults = faults;
    return out;
  }

  const result = { homeNetwork: await drive("/"), relay: await drive("/c/room") };
  await context.close();
  return result;
}
