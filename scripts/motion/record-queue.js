// <wtl> project: orca | file: scripts/motion/record-queue.js | author: watchthelight </wtl>
// Records a drag in the queue of the design laboratory, for the motion record in
// docs/design/motion.md. Run through the Playwright MCP tool (browser_run_code_unsafe with
// this file), with the development server on port 1420. It writes the frames the browser
// painted, as JPEG files with their times, to scripts/motion/frame-sink.mjs (run RUN), and returns the intervals
// between animation frames during the drag, which show whether frames were dropped.
async (page) => {
  const RUN = "queue-after";
  const SINK = "http://127.0.0.1:8791";

  await page.setViewportSize({ width: 1100, height: 740 });
  await page.goto("http://localhost:1420/?lab=playing&queue=8&art=warm");
  await page.waitForSelector("[data-upcoming] .row__grip");
  await page.waitForTimeout(800);

  // Every frame the page draws, with its time.
  await page.evaluate(() => {
    window.__frames = [];
    const tick = (time) => {
      window.__frames.push(time);
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });

  const cdp = await page.context().newCDPSession(page);
  let count = 0;
  const times = [];
  cdp.on("Page.screencastFrame", async (frame) => {
    count += 1;
    const name = `frame-${String(count).padStart(4, "0")}.jpg`;
    await page.request.post(`${SINK}/frame?run=${RUN}&name=${name}`, { data: Buffer.from(frame.data, "base64") });
    times.push(`${name} ${frame.metadata.timestamp}`);
    await cdp.send("Page.screencastFrameAck", { sessionId: frame.sessionId }).catch(() => {});
  });
  await cdp.send("Page.startScreencast", { format: "jpeg", quality: 80, everyNthFrame: 1 });

  const grips = page.locator("[data-upcoming] .row__grip");
  const from = await grips.nth(5).boundingBox();
  const to = await grips.nth(1).boundingBox();
  const start = await page.evaluate(() => performance.now());
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  // Up the list over about a second, as a hand would, then back down a little, then let go.
  const steps = 60;
  for (let i = 1; i <= steps; i += 1) {
    const y = from.y + ((to.y - from.y) * i) / steps;
    await page.mouse.move(from.x + from.width / 2, y + from.height / 2);
    await page.waitForTimeout(16);
  }
  for (let i = 1; i <= 15; i += 1) {
    await page.mouse.move(from.x + from.width / 2, to.y + from.height / 2 + i * 2);
    await page.waitForTimeout(16);
  }
  await page.mouse.up();
  // A second change right after, from the keyboard, while the first may still be settling.
  await page.waitForTimeout(120);
  await page.keyboard.down("Alt");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.up("Alt");
  await page.waitForTimeout(900);
  const end = await page.evaluate(() => performance.now());
  await cdp.send("Page.stopScreencast");
  await page.request.post(`${SINK}/note?run=${RUN}`, { data: times.join("\n") });

  const frames = await page.evaluate(([a, b]) => window.__frames.filter((t) => t >= a && t <= b), [start, end]);
  const gaps = frames.slice(1).map((t, i) => t - frames[i]);
  gaps.sort((a, b) => a - b);
  const pick = (q) => Math.round(gaps[Math.floor(q * (gaps.length - 1))] * 10) / 10;
  return {
    painted: count,
    animationFrames: frames.length,
    medianMs: pick(0.5),
    p95Ms: pick(0.95),
    worstMs: Math.round(gaps[gaps.length - 1] * 10) / 10,
    over25ms: gaps.filter((g) => g > 25).length,
  };
}
