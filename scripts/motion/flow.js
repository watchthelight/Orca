// <wtl> project: orca | file: scripts/motion/flow.js | author: watchthelight </wtl>
// Watches the way from Home (or Join) into a Pod in the design laboratory, frame by frame.
// For each case it presses the button and reads, on every animation frame, how opaque the
// screen that leaves and the one that arrives are and how much either is blurred. It also
// takes pictures as fast as the browser gives them, named <case>-<ms since the press>.jpg,
// and once more with every animation slowed to a tenth (`slowed`), where a picture every
// 50 ms is a picture every 5 ms of the movement: that is the frame-by-frame look.
//
// Run through the Playwright MCP tool (browser_run_code_unsafe with this file) with the
// development server on port 1420. The Pod is made up (`flow=<ms>`, lab/Lab.svelte): what is
// read here is the drawing, not a connection. Every result is Passed simulation at best.
async (page) => {
  const BASE = "http://localhost:1420/";
  // Where the pictures go. Outside the repository: they are looked at, not kept.
  const OUT = "C:/OrcaVM/flow-frames";
  const out = {};

  async function open(query) {
    await page.setViewportSize({ width: 1100, height: 740 });
    await page.goto("about:blank");
    await page.goto(`${BASE}?${query}`);
    await page.bringToFront();
    await page.waitForSelector(".home__action, .middle__action");
    await page.waitForTimeout(600);
  }

  /** Reads every frame, from now on, what the screens on the surface look like. */
  const watch = () =>
    page.evaluate(() => {
      window.__frames = [];
      const began = performance.now();
      const read = () => {
        const screens = [...document.querySelectorAll(".surface__screen")].filter((one) => one.parentElement?.parentElement?.closest(".surface__screen") === null || true);
        const top = [...document.querySelector(".surface").children];
        window.__frames.push({
          at: Math.round(performance.now() - began),
          screens: top.map((one) => ({
            opacity: Number(getComputedStyle(one).opacity).toFixed(2),
            inert: one.inert,
            blur: (() => {
              const soft = one.querySelector(".home__stack, .middle__column, .invite, .join");
              const filter = soft === null ? "none" : getComputedStyle(soft).filter;
              return filter === "none" ? 0 : Number(/blur\(([\d.]+)px\)/.exec(filter)?.[1] ?? 0);
            })(),
            what: one.querySelector(".pod") ? "pod" : one.querySelector(".home") ? "home" : one.querySelector(".join") ? "join" : "other",
          })),
          label: document.querySelector(".home__action .swap, .middle__action .swap")?.textContent.trim().replace(/\s+/g, " ") ?? null,
        });
        window.__watching = requestAnimationFrame(read);
      };
      read();
    });
  const frames = () => page.evaluate(() => (cancelAnimationFrame(window.__watching), window.__frames));

  /** Watches the page from the press for `ms` milliseconds, with pictures if asked. */
  async function record(name, ms, act, pictures = true, every = 2) {
    await watch();
    const pressed = Date.now();
    const acting = act();
    let kept = 0;
    while (Date.now() - pressed < ms) {
      if (pictures) {
        const at = Date.now() - pressed;
        await page.screenshot({ path: `${OUT}/${name}-${String(at).padStart(4, "0")}.jpg`, type: "jpeg", quality: 80 });
        kept += 1;
      } else {
        await page.waitForTimeout(40);
      }
    }
    await acting;
    const read = await frames();
    const gaps = read.slice(1).map((frame, index) => frame.at - read[index].at);
    // What a person could have seen wrong, read from the frames themselves.
    const visible = (frame) => frame.screens.reduce((sum, one) => sum + Number(one.opacity), 0);
    return {
      pictures: kept,
      framesRead: read.length,
      longestGapMs: Math.max(0, ...gaps),
      mostScreensAtOnce: Math.max(...read.map((frame) => frame.screens.length)),
      // The least that was on show at any moment: 0 would be an empty window.
      leastOnShow: Math.min(...read.map(visible)).toFixed(2),
      mostBlurPx: Math.max(...read.flatMap((frame) => frame.screens.map((one) => one.blur))),
      labels: [...new Set(read.map((frame) => frame.label))],
      firstFrameWithThePod: read.find((frame) => frame.screens.some((one) => one.what === "pod"))?.at ?? null,
      podFullyThereAt: read.find((frame) => frame.screens.length === 1 && frame.screens[0].what === "pod" && frame.screens[0].opacity === "1.00")?.at ?? null,
      endsWith: read.at(-1).screens.map((one) => `${one.what}@${one.opacity}`),
      timeline: read.filter((frame, index) => index % every === 0 && frame.at < 520).map((frame) => `${frame.at}: ${frame.screens.map((one) => `${one.what} ${one.opacity}${one.blur ? ` b${one.blur.toFixed(1)}` : ""}`).join(" | ")}${frame.label ? ` [${frame.label}]` : ""}`),
    };
  }

  const create = () => page.locator(".home__action").first().click();

  // A Pod that is there at once: nothing may show in between. Read without pictures first,
  // so that taking them does not slow what is timed.
  await open("lab=home&flow=0");
  out.instant = await record("instant", 700, create, false);

  // The same once more with every animation at a tenth of its speed, for the pictures.
  await open("lab=home&flow=0");
  {
    const session = await page.context().newCDPSession(page);
    await session.send("Animation.enable");
    await session.send("Animation.setPlaybackRate", { playbackRate: 0.1 });
    out.slowed = await record("slowed", 3200, create);
    await session.send("Animation.setPlaybackRate", { playbackRate: 1 });
    await session.detach();
  }

  // One that takes less than the wait before anything is said (WAIT_MS, 180 ms).
  await open("lab=home&flow=120");
  out.quick = await record("quick", 800, create);

  // A slow one: the button says Connecting, and the Pod then arrives.
  await open("lab=home&flow=900");
  out.slow = await record("slow", 1700, create);

  // One that fails: the screen stays, the label goes back, the reason shows.
  await open("lab=home&flow=fail&after=500");
  out.failed = await record("failed", 1100, create);
  out.failed.reason = await page.locator("#home-failure").textContent().then((text) => text.trim());

  // One that never answers, cancelled.
  await open("lab=home&flow=never");
  out.cancelled = await record("cancelled", 1300, async () => {
    await create();
    await page.waitForTimeout(500);
    await page.getByRole("button", { name: "Cancel" }).click();
  });
  out.cancelled.buttonsAfter = await page.locator(".home__action").allTextContents().then((all) => all.map((text) => text.trim().replace(/\s+/g, " ")));

  // A change of mind while the Pod is still arriving: it leaves from where it stands.
  await open("lab=home&flow=0");
  out.interrupted = await record(
    "interrupted",
    900,
    async () => {
      await create();
      await page.waitForTimeout(130);
      await page.evaluate(() => window.__flow.leave());
    },
    false,
    1,
  );

  // The same way in from the code field.
  await open("lab=join&flow=700");
  await page.locator("input.field").fill("K7VX4P");
  out.joinSlow = await record("join-slow", 1500, () => page.locator(".middle__action").first().click());

  // With less motion asked for: one cut, nothing in between.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await open("lab=home&flow=0");
  out.reducedMotion = await record("reduced", 500, create);
  await page.emulateMedia({ reducedMotion: "no-preference" });

  return out;
}
