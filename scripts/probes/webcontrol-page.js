// <wtl> project: orca | file: scripts/probes/webcontrol-page.js | author: watchthelight </wtl>
// Drives the two phone pages of Web Control against scripts/probes/webcontrol-mock.mjs and
// returns what each page did: what a button said before and after the Pod's answer, how a
// refused add and a lost answer are told apart, whether the rows of the queue survived somebody
// else's change, how large the targets are, and what the page says when Orca cannot be reached.
// Run through the Playwright MCP tool (browser_run_code_unsafe with this file) with the mock on
// port 8765. The Pod is made up: every result is Passed simulation.
async (page) => {
  const BASE = "http://127.0.0.1:8765";
  const mock = (body) =>
    page.request.post(`${BASE}/mock`, { data: body }).then((answer) => answer.json());
  const calm = { lag: 0, refuse: [], lose: [], down: false, pod: true };

  async function drive(path) {
    const out = {};
    await page.setViewportSize({ width: 390, height: 844 });
    await mock(calm);
    // From an empty page, so that an address that differs only after the # loads anew.
    await page.goto("about:blank");
    await page.goto(`${BASE}${path}#t=test`);
    await page.waitForSelector(".item");
    await page.waitForTimeout(600);

    out.heading = await page.evaluate(() => {
      const h1 = document.querySelector("h1");
      return { text: h1.textContent, transform: getComputedStyle(h1).textTransform };
    });

    const add = page.locator(".result button").first();
    const said = page.locator(".result .outcome").first();
    const queued = () => page.locator(".item").count();

    // A search result is added while the Pod answers slowly.
    await mock({ lag: 700 });
    await page.fill("#search", "tide");
    await page.waitForSelector(".result button", { timeout: 5000 });
    await add.click();
    await page.waitForTimeout(80);
    out.slowAdd = { at80ms: await add.textContent() };
    await page.waitForTimeout(350);
    out.slowAdd.at430ms = await add.textContent();
    await page.waitForTimeout(500);
    out.slowAdd.afterTheAnswer = await add.textContent();

    // The Pod refuses an add: nothing was added, and the row says so.
    await page.waitForTimeout(1800);
    await mock({ lag: 150, refuse: ["add"] });
    let rows = await queued();
    await add.click();
    await page.waitForTimeout(60);
    const early = await add.textContent();
    await page.waitForTimeout(1500);
    out.refusedAdd = {
      saidWhileWaiting: early,
      button: await add.textContent(),
      besideTheButton: await said.textContent(),
      rowsAdded: (await queued()) - rows,
    };

    // The Pod takes the add and the answer is lost: the row sends the listener to the queue,
    // and settles by itself once the queue shows the track.
    await mock({ lag: 0, refuse: [], lose: ["add"] });
    rows = await queued();
    await add.click();
    await page.waitForTimeout(350);
    out.lostAnswer = { button: await add.textContent(), besideTheButton: await said.textContent() };
    await page.waitForTimeout(1500);
    out.lostAnswer.onceTheQueueShowsIt = {
      button: await add.textContent(),
      besideTheButton: await said.textContent(),
      rowsAdded: (await queued()) - rows,
    };
    await mock(calm);
    await page.fill("#search", "");

    // The same button in the library.
    await page.click("#libbtn");
    await page.waitForSelector(".shelf");
    await page.locator(".shelf").nth(1).click();
    await page.waitForSelector("#libbody .result button");
    const fromShelf = page.locator("#libbody .result button").first();
    await mock({ refuse: ["add"] });
    await fromShelf.click();
    await page.waitForTimeout(400);
    out.libraryAdd = {
      refused: {
        button: await fromShelf.textContent(),
        besideTheButton: await page.locator("#libbody .outcome").first().textContent(),
      },
    };
    await mock(calm);
    rows = await queued();
    await fromShelf.click();
    await page.waitForTimeout(400);
    out.libraryAdd.accepted = { button: await fromShelf.textContent() };
    await page.waitForTimeout(1200);
    out.libraryAdd.accepted.rowsAdded = (await queued()) - rows;
    await page.click("#libbtn");

    // Somebody else adds and moves while this page shows the queue.
    await page.waitForTimeout(1200);
    await page.evaluate(() => {
      window.__rows = Array.from(document.querySelectorAll(".item"));
      window.__started = 0;
      document.addEventListener("animationstart", (event) => {
        if (event.animationName === "rowin" && event.target.closest(".queue")) window.__started += 1;
      });
      document.querySelectorAll(".item .rm")[1].focus();
    });
    const focused = await page.evaluate(() => document.activeElement.getAttribute("data-remove"));
    await mock({ other: "add" });
    await page.waitForTimeout(1300);
    await mock({ other: "move" });
    await page.waitForTimeout(1300);
    out.queueUnderChanges = await page.evaluate((focused) => {
      const now = Array.from(document.querySelectorAll(".item"));
      return {
        rowsBefore: window.__rows.length,
        rowsNow: now.length,
        rowsKeptAsTheSameElements: window.__rows.filter((row) => now.includes(row)).length,
        entrancesPlayed: window.__started,
        focusStillOnTheSameButton: document.activeElement.getAttribute("data-remove") === focused,
      };
    }, focused);

    // Playing a row now and removing it: two targets, side by side, each with its own name.
    out.targets = await page.evaluate(() => {
      const row = document.querySelector(".item");
      const jump = row.querySelector(".jump").getBoundingClientRect();
      const remove = row.querySelector(".rm").getBoundingClientRect();
      return {
        removeIsInsideThePlayTarget: row.querySelector(".rm").closest("[data-jump]") !== null,
        remove: `${Math.round(remove.width)}x${Math.round(remove.height)}`,
        play: `${Math.round(jump.width)}x${Math.round(jump.height)}`,
        names: [row.querySelector(".jump").getAttribute("aria-label"), row.querySelector(".rm").getAttribute("aria-label")],
      };
    });

    // A search that fails, a search that finds nothing, and a good one after them.
    const searchSaid = () => page.evaluate(() => document.querySelector("#searchsaid").textContent);
    await page.fill("#search", "fail");
    await page.waitForTimeout(700);
    out.search = { failed: await searchSaid() };
    await page.fill("#search", "zzzz");
    await page.waitForTimeout(700);
    out.search.noMatches = await searchSaid();
    await page.fill("#search", "tide");
    await page.waitForTimeout(700);
    out.search.afterAGoodOne = (await searchSaid()) || "(nothing said)";
    out.search.typedTextKept = await page.inputValue("#search");
    await page.fill("#search", "");

    // The computer goes out of reach and comes back.
    await mock({ down: true });
    await page.waitForTimeout(2600);
    out.outOfReach = await page.evaluate(() => ({
      dimmed: document.body.classList.contains("off"),
      said: document.querySelector(".toast.show")?.textContent ?? "",
    }));
    await mock({ down: false });
    await page.waitForTimeout(2600);
    out.backInReach = await page.evaluate(() => ({
      dimmed: document.body.classList.contains("off"),
      said: document.querySelector(".toast")?.textContent ?? "",
    }));

    out.safeArea = await page.evaluate(() => {
      const css =
        Array.from(document.styleSheets[0].cssRules).find((rule) => rule.selectorText === "body")?.style.padding ?? "";
      return ["top", "right", "bottom", "left"].filter((side) => css.includes(`safe-area-inset-${side}`));
    });
    return out;
  }

  return { homeNetwork: await drive("/"), relay: await drive("/c/room") };
}
