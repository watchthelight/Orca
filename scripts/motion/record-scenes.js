// <wtl> project: orca | file: scripts/motion/record-scenes.js | author: watchthelight </wtl>
// Records the motion scenes of docs/design/motion.md in the design laboratory, one run per
// scene, through the Playwright MCP tool (browser_run_code_unsafe with this file) and the frame
// sink (scripts/motion/frame-sink.mjs on port 8791). Set LABEL to "before" or "after". Returns,
// per scene, the frames painted and the spacing of animation frames while it ran.
async (page) => {
  const LABEL = "after";
  const SINK = "http://127.0.0.1:8791";
  const LAB = "http://localhost:1420/?lab=";

  async function record(name, url, act) {
    const run = `${name}-${LABEL}`;
    await page.setViewportSize({ width: 1100, height: 740 });
    await page.goto(LAB + url);
    await page.waitForTimeout(1200);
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
    cdp.on("Page.screencastFrame", async (frame) => {
      count += 1;
      const file = `frame-${String(count).padStart(4, "0")}.jpg`;
      await page.request.post(`${SINK}/frame?run=${run}&name=${file}`, {
        data: Buffer.from(frame.data, "base64"),
      });
      await cdp.send("Page.screencastFrameAck", { sessionId: frame.sessionId }).catch(() => {});
    });
    await cdp.send("Page.startScreencast", { format: "jpeg", quality: 80 });
    const start = await page.evaluate(() => performance.now());
    await act();
    await page.waitForTimeout(900);
    const end = await page.evaluate(() => performance.now());
    await cdp.send("Page.stopScreencast");
    await cdp.detach();
    const frames = await page.evaluate(
      ([a, b]) => (window.__frames ?? []).filter((t) => t >= a && t <= b),
      [start, end],
    );
    const gaps = frames.slice(1).map((t, i) => t - frames[i]).sort((a, b) => a - b);
    const at = (q) => Math.round(gaps[Math.floor(q * (gaps.length - 1))] * 10) / 10;
    return {
      scene: name,
      painted: count,
      medianMs: at(0.5),
      p95Ms: at(0.95),
      worstMs: Math.round(gaps[gaps.length - 1] * 10) / 10,
      over25ms: gaps.filter((g) => g > 25).length,
    };
  }

  const results = [];

  // Three moves from the keyboard, faster than one can settle: each bends the last.
  results.push(
    await record("rapid-keys", "playing&queue=8&art=warm", async () => {
      await page.locator("[data-upcoming] .row__main").nth(5).focus();
      for (let i = 0; i < 3; i += 1) {
        await page.keyboard.down("Alt");
        await page.keyboard.press("ArrowUp");
        await page.keyboard.up("Alt");
        await page.waitForTimeout(70);
      }
    }),
  );

  // Two track changes in quick succession: covers and the light behind them cross.
  results.push(
    await record("next-track", "playing&queue=8&art=warm", async () => {
      const next = page.getByRole("button", { name: /next/i }).first();
      await next.click();
      await page.waitForTimeout(150);
      await next.click();
    }),
  );

  // From the start screen to the settings and back.
  results.push(
    await record("screen", "home", async () => {
      await page.getByRole("button", { name: /settings/i }).first().click();
      await page.waitForTimeout(500);
      await page.getByRole("button", { name: /back/i }).first().click();
    }),
  );

  // A dialog arriving.
  results.push(
    await record("dialog", "home", async () => {
      // A new page: its frames are counted from its own start, so only what was painted counts.
      await page.goto(LAB + "crash");
    }),
  );

  return results;
}
