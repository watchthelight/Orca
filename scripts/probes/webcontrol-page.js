// <wtl> project: orca | file: scripts/probes/webcontrol-page.js | author: watchthelight </wtl>
// Drives the phone page of Web Control against scripts/probes/webcontrol-mock.mjs and returns
// what the page did: what a button said before and after the Pod's answer, whether the rows of
// the queue survived somebody else's change, how large the targets are, and what the page says
// when Orca cannot be reached. Run through the Playwright MCP tool (browser_run_code_unsafe with
// this file) with the mock on PORT. The Pod is made up: every result is Passed simulation.
async (page) => {
  const PORT = globalThis.__webcontrolPort ?? 8765;
  const BASE = `http://127.0.0.1:${PORT}`;
  const out = {};
  const mock = (body) =>
    page.request.post(`${BASE}/mock`, { data: body }).then((answer) => answer.json());

  await page.setViewportSize({ width: 390, height: 844 });
  await mock({ lag: 0, refuse: [], down: false, pod: true });
  await page.goto(`${BASE}/#t=test`);
  await page.waitForSelector(".item");
  await page.waitForTimeout(600);

  out.heading = await page.evaluate(() => {
    const h1 = document.querySelector("h1");
    return { text: h1.textContent, transform: getComputedStyle(h1).textTransform };
  });

  // A search result is added while the Pod answers slowly.
  await mock({ lag: 700 });
  await page.fill("#search", "tide");
  await page.waitForSelector(".result button", { timeout: 5000 });
  const add = page.locator(".result button").first();
  const label = () => add.textContent();
  await add.click();
  await page.waitForTimeout(80);
  out.add = { at80ms: await label() };
  await page.waitForTimeout(350);
  out.add.at430ms = await label();
  await page.waitForTimeout(500);
  out.add.afterTheAnswer = await label();

  // The Pod refuses an add.
  await page.waitForTimeout(1800);
  await mock({ lag: 150, refuse: ["add"] });
  await add.click();
  await page.waitForTimeout(60);
  const early = await label();
  await page.waitForTimeout(500);
  out.refusedAdd = {
    saidWhileWaiting: early,
    after: await label(),
    toast: await page.evaluate(() => document.querySelector(".toast.show")?.textContent ?? ""),
  };
  await mock({ lag: 0, refuse: [] });
  await page.fill("#search", "");

  // Somebody else adds, removes and moves while this page shows the queue.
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

  // Playing a row now and removing it: two targets, side by side.
  out.targets = await page.evaluate(() => {
    const row = document.querySelector(".item");
    const jump = (row.querySelector(".jump") ?? row).getBoundingClientRect();
    const remove = row.querySelector(".rm").getBoundingClientRect();
    const nested = row.querySelector(".rm").closest("[data-jump]") !== null;
    return {
      removeIsInsideThePlayTarget: nested,
      gapPx: Math.round(remove.left - jump.right),
      remove: `${Math.round(remove.width)}x${Math.round(remove.height)}`,
      play: `${Math.round(jump.width)}x${Math.round(jump.height)}`,
    };
  });

  // A search that fails, and a search that finds nothing.
  await page.fill("#search", "fail");
  await page.waitForTimeout(700);
  out.searchFailed = await page.evaluate(() => document.querySelector("#searchsaid")?.textContent ?? "(nothing said)");
  await page.fill("#search", "zzzz");
  await page.waitForTimeout(700);
  out.searchEmpty = await page.evaluate(() => document.querySelector("#searchsaid")?.textContent ?? "(nothing said)");
  await page.fill("#search", "");

  // The computer goes out of reach and comes back.
  await mock({ down: true });
  await page.waitForTimeout(2600);
  out.down = await page.evaluate(() => ({
    dimmed: document.body.classList.contains("off"),
    toast: document.querySelector(".toast.show")?.textContent ?? "",
  }));
  await mock({ down: false });
  await page.waitForTimeout(2600);
  out.backUp = await page.evaluate(() => ({
    dimmed: document.body.classList.contains("off"),
    toast: document.querySelector(".toast")?.textContent ?? "",
    rows: document.querySelectorAll(".item").length,
  }));

  out.safeArea = await page.evaluate(() => {
    const css = Array.from(document.styleSheets[0].cssRules).find((rule) => rule.selectorText === "body")?.style.padding ?? "";
    return ["top", "right", "bottom", "left"].filter((side) => css.includes(`safe-area-inset-${side}`));
  });
  return out;
}
