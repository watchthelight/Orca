// <wtl> project: orca | file: scripts/motion/queue-stress.js | author: watchthelight </wtl>
// Puts the queue of the design laboratory through what two listeners do to it at once, and
// returns what was read from the page: where the carried row was drawn against the pointer,
// what was sent, what the list said afterwards. Run through the Playwright MCP tool
// (browser_run_code_unsafe with this file) with the development server on port 1420. The
// laboratory's Pod answers late (`lag`) and can refuse (`refuse`), and `window.__lab` acts as
// the other listener. Nothing here is a real Pod: every result is Passed simulation at best.
async (page) => {
  const BASE = "http://localhost:1420/";
  const out = {};

  async function open(query) {
    await page.setViewportSize({ width: 1100, height: 740 });
    // The queue is on show, whatever an earlier look at the laboratory left behind.
    await page.addInitScript(() => localStorage.setItem("orca.queue-hidden", "0"));
    await page.goto(`${BASE}?${query}`);
    await page.waitForSelector("[data-upcoming] .row__main");
    await page.waitForTimeout(700);
    await page.evaluate(() => {
      window.__sent = [];
      const lab = window.__lab;
      const send = lab.send.bind(lab);
      lab.send = (command) => {
        window.__sent.push(command);
        return send(command);
      };
    });
  }

  const ids = () =>
    page.evaluate(() => Array.from(document.querySelectorAll("[data-upcoming]"), (row) => row.dataset.id));
  const sent = () => page.evaluate(() => window.__sent.map((command) => command.do));
  const rowBox = (id) =>
    page.evaluate((id) => {
      const row = document.querySelector(`[data-upcoming][data-id="${id}"]`);
      if (row === null) return null;
      const box = row.getBoundingClientRect();
      return { top: box.top, height: box.height };
    }, id);
  const gripOf = async (id) => {
    const box = await page.locator(`[data-upcoming][data-id="${id}"] .row__grip`).boundingBox();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  };
  const shifted = () =>
    page.evaluate(() =>
      Array.from(document.querySelectorAll("[data-upcoming]")).filter((row) => row.style.transform !== "").length,
    );
  const said = () =>
    page.evaluate(() => ({
      live: document.querySelector(".queue [aria-live]")?.textContent ?? "",
      notice: document.querySelector(".people__notice")?.textContent?.trim() ?? "",
    }));

  // 1. The second of two identical tracks is carried while somebody else puts a track above it.
  await open("lab=playing&queue=6&lag=120");
  await page.evaluate(() => {
    const lab = window.__lab;
    const twin = lab.track(8);
    lab.other({ do: "add", tracks: [twin, structuredClone(twin)], place: { at: "next" } }, 1);
  });
  await page.waitForTimeout(500);
  {
    const before = await ids();
    const carried = before[1];
    const grip = await gripOf(carried);
    const startBox = await rowBox(carried);
    const offset = grip.y - startBox.top;
    await page.mouse.move(grip.x, grip.y);
    await page.mouse.down();
    for (let step = 1; step <= 20; step += 1) {
      await page.mouse.move(grip.x, grip.y + step * 7);
      await page.waitForTimeout(12);
    }
    const y = grip.y + 140;
    const held = await rowBox(carried);
    await page.evaluate(() => {
      const lab = window.__lab;
      lab.other({ do: "add", tracks: [lab.track(3)], place: { at: "next" } }, 2);
    });
    await page.waitForTimeout(350);
    const afterInsert = await rowBox(carried);
    // The rows the pointer is between now, by where the layout has them.
    const around = await page.evaluate(
      ([y, carried]) => {
        const rows = Array.from(document.querySelectorAll("[data-upcoming]")).filter(
          (row) => row.dataset.id !== carried,
        );
        const list = rows[0].parentElement;
        const at = y - list.getBoundingClientRect().top + list.scrollTop;
        let after = null;
        let before = null;
        for (const row of rows) {
          if (row.offsetTop + row.offsetHeight / 2 <= at) after = row.dataset.id;
          else if (before === null) before = row.dataset.id;
        }
        return { after, before };
      },
      [y, carried],
    );
    await page.mouse.move(grip.x, y + 1);
    await page.waitForTimeout(60);
    const afterMove = await rowBox(carried);
    await page.mouse.up();
    await page.waitForTimeout(900);
    const after = await ids();
    const at = after.indexOf(carried);
    out.insertDuringDrag = {
      rowOffToPointerBeforeInsert: Math.round(y - held.top - offset),
      rowOffToPointerAfterInsert: Math.round(y - afterInsert.top - offset),
      rowOffToPointerAfterNextMove: Math.round(y + 1 - afterMove.top - offset),
      sent: await sent(),
      landedBetweenTheRowsUnderThePointer:
        (around.after === null || after[at - 1] === around.after) &&
        (around.before === null || after[at + 1] === around.before),
      stillShifted: await shifted(),
    };
  }

  // 2. The row is held still at the lower edge of a long list.
  await open("lab=playing&queue=20");
  {
    const before = await ids();
    const carried = before[1];
    const grip = await gripOf(carried);
    const offset = grip.y - (await rowBox(carried)).top;
    const frame = await page.locator(".queue__rows").boundingBox();
    const edge = frame.y + frame.height - 10;
    await page.mouse.move(grip.x, grip.y);
    await page.mouse.down();
    for (let step = 1; step <= 20; step += 1) {
      await page.mouse.move(grip.x, grip.y + ((edge - grip.y) * step) / 20);
      await page.waitForTimeout(12);
    }
    const top = () => page.evaluate(() => document.querySelector(".queue__rows").scrollTop);
    const atEdge = await top();
    await page.waitForTimeout(900);
    const afterHold = await top();
    const box = await rowBox(carried);
    await page.mouse.up();
    await page.waitForTimeout(700);
    out.holdAtEdge = {
      scrolledWhileHeldStillPx: Math.round(afterHold - atEdge),
      rowOffToPointerPx: Math.round(edge - box.top - offset),
      sent: await sent(),
    };
  }

  // 3. A drop, and Alt+Up before the row has settled. The row keeps the focus and the list its place.
  await open("lab=playing&queue=8&lag=80");
  {
    const before = await ids();
    const carried = before[4];
    await page.evaluate(
      (id) => document.querySelector(`[data-id="${id}"] .row__main`).focus(),
      carried,
    );
    const grip = await gripOf(carried);
    await page.mouse.move(grip.x, grip.y);
    await page.mouse.down();
    for (let step = 1; step <= 12; step += 1) {
      await page.mouse.move(grip.x, grip.y - step * 9.5);
      await page.waitForTimeout(12);
    }
    await page.mouse.up();
    await page.waitForTimeout(60);
    await page.keyboard.down("Alt");
    await page.keyboard.press("ArrowUp");
    await page.keyboard.up("Alt");
    await page.waitForTimeout(1200);
    const after = await ids();
    out.dropThenAltUp = {
      from: 4,
      landedAt: after.indexOf(carried),
      sent: await sent(),
      focusOnTheRow: await page.evaluate(
        (id) => document.activeElement?.closest("[data-id]")?.dataset.id === id,
        carried,
      ),
      ...(await said()),
    };
  }

  // 4. Escape during a drag, with the focus somewhere else.
  await open("lab=playing&queue=8");
  {
    const before = await ids();
    const carried = before[2];
    await page.evaluate(() => document.getElementById("queue-add").focus());
    const grip = await gripOf(carried);
    await page.mouse.move(grip.x, grip.y);
    await page.mouse.down();
    for (let step = 1; step <= 10; step += 1) {
      await page.mouse.move(grip.x, grip.y + step * 12);
      await page.waitForTimeout(12);
    }
    await page.keyboard.press("Escape");
    await page.waitForTimeout(400);
    const shiftedAfterEscape = await shifted();
    await page.mouse.up();
    await page.waitForTimeout(500);
    out.escape = {
      shiftedAfterEscape,
      sent: await sent(),
      orderKept: JSON.stringify(await ids()) === JSON.stringify(before),
    };
  }

  // 5. The host locks the queue while a guest carries a row.
  await open("lab=playing-guest&queue=8");
  {
    const before = await ids();
    const carried = before[2];
    const grip = await gripOf(carried);
    await page.mouse.move(grip.x, grip.y);
    await page.mouse.down();
    for (let step = 1; step <= 10; step += 1) {
      await page.mouse.move(grip.x, grip.y + step * 12);
      await page.waitForTimeout(12);
    }
    await page.evaluate(() => {
      const lab = window.__lab;
      lab.view = { ...lab.view, permissions: { ...lab.view.permissions, queue: false } };
    });
    await page.waitForTimeout(400);
    const shiftedAfterLock = await shifted();
    const draggingClass = await page.evaluate(
      () => document.querySelector(".queue__rows").classList.contains("queue__rows--dragging"),
    );
    await page.mouse.up();
    await page.waitForTimeout(500);
    out.lockDuringDrag = {
      shiftedAfterLock,
      stillDragging: draggingClass,
      sent: await sent(),
      orderKept: JSON.stringify(await ids()) === JSON.stringify(before),
      ...(await said()),
    };
  }

  // 6. The host refuses a move.
  await open("lab=playing&queue=8&lag=200&refuse=move");
  {
    const before = await ids();
    const carried = before[1];
    await page.evaluate(
      (id) => document.querySelector(`[data-id="${id}"] .row__main`).focus(),
      carried,
    );
    await page.keyboard.down("Alt");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.up("Alt");
    await page.waitForTimeout(90);
    const during = await ids();
    const saidDuring = await said();
    await page.waitForTimeout(900);
    out.refusedMove = {
      shownMovedWhilePending: during.indexOf(carried) === 2,
      saidWhilePending: saidDuring.live,
      backAfterRefusal: (await ids()).indexOf(carried) === 1,
      focusOnTheRow: await page.evaluate(
        (id) => document.activeElement?.closest("[data-id]")?.dataset.id === id,
        carried,
      ),
      ...(await said()),
    };
  }

  // 7. Somebody removes the row that is being carried.
  await open("lab=playing&queue=8");
  {
    const before = await ids();
    const carried = before[2];
    const grip = await gripOf(carried);
    await page.mouse.move(grip.x, grip.y);
    await page.mouse.down();
    for (let step = 1; step <= 10; step += 1) {
      await page.mouse.move(grip.x, grip.y + step * 12);
      await page.waitForTimeout(12);
    }
    await page.evaluate((id) => window.__lab.other({ do: "remove", item: id }, 1), carried);
    await page.waitForTimeout(400);
    const shiftedAfterRemoval = await shifted();
    await page.mouse.up();
    await page.waitForTimeout(400);
    out.removedWhileCarried = { shiftedAfterRemoval, sent: await sent() };
  }

  // 8. A move is still on its way to the host when somebody else adds a track at the top.
  await open("lab=playing&queue=8&lag=300");
  {
    const before = await ids();
    const carried = before[1];
    await page.evaluate(
      (id) => document.querySelector(`[data-id="${id}"] .row__main`).focus(),
      carried,
    );
    await page.evaluate((id) => {
      window.__places = [];
      const read = () => {
        const rows = Array.from(document.querySelectorAll("[data-upcoming]"), (row) => row.dataset.id);
        // Counted from the end, so a row added at the top does not count as a move.
        const place = rows.length - rows.indexOf(id);
        if (window.__places.at(-1) !== place) window.__places.push(place);
        if (!window.__stop) requestAnimationFrame(read);
      };
      requestAnimationFrame(read);
    }, carried);
    await page.keyboard.down("Alt");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.up("Alt");
    await page.waitForTimeout(80);
    await page.evaluate(() => {
      const lab = window.__lab;
      lab.other({ do: "add", tracks: [lab.track(5)], place: { at: "next" } }, 1);
    });
    await page.waitForTimeout(1200);
    out.moveOverAnotherEdit = {
      placesFromTheEndSeen: await page.evaluate(() => ((window.__stop = true), window.__places)),
      scrollTop: await page.evaluate(() => document.querySelector(".queue__rows").scrollTop),
    };
  }

  // 9. The list is scrolled down when somebody else adds a track at the top: what is on screen
  // stays where it is.
  await open("lab=playing&queue=20");
  {
    await page.evaluate(() => (document.querySelector(".queue__rows").scrollTop = 400));
    await page.waitForTimeout(200);
    const first = await page.evaluate(() => {
      const list = document.querySelector(".queue__rows");
      const top = list.getBoundingClientRect().top;
      const row = Array.from(list.querySelectorAll("[data-upcoming]")).find(
        (other) => other.getBoundingClientRect().top >= top,
      );
      return { id: row.dataset.id, top: row.getBoundingClientRect().top };
    });
    await page.evaluate(() => {
      const lab = window.__lab;
      lab.other({ do: "add", tracks: [lab.track(2)], place: { at: "next" } }, 1);
    });
    await page.waitForTimeout(900);
    const after = await rowBox(first.id);
    out.addAboveWhileScrolled = { firstVisibleRowMovedPx: Math.round(after.top - first.top), ...(await said()) };
  }

  // 10. Somebody else removes the row that holds the keyboard focus: its neighbour takes it.
  await open("lab=playing&queue=8");
  {
    const before = await ids();
    await page.evaluate(
      (id) => document.querySelector(`[data-id="${id}"] .row__main`).focus(),
      before[3],
    );
    await page.evaluate((id) => window.__lab.other({ do: "remove", item: id }, 1), before[3]);
    await page.waitForTimeout(500);
    out.focusedRowRemovedByOther = {
      focusOnTheNextRow: await page.evaluate(
        (id) => document.activeElement?.closest("[data-id]")?.dataset.id === id,
        before[4],
      ),
      ...(await said()),
    };
  }

  // 11. A change that waits for a slow host is shown as waiting, and not before a moment has passed.
  await open("lab=playing&queue=8&lag=900");
  {
    const before = await ids();
    await page.evaluate(
      (id) => document.querySelector(`[data-id="${id}"] .row__main`).focus(),
      before[1],
    );
    await page.keyboard.down("Alt");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.up("Alt");
    const dim = () =>
      page.evaluate((id) => {
        const row = document.querySelector(`[data-id="${id}"]`);
        return {
          busy: row.getAttribute("aria-busy"),
          opacity: Number(getComputedStyle(row.querySelector(".row__main")).opacity),
        };
      }, before[1]);
    await page.waitForTimeout(90);
    const early = await dim();
    await page.waitForTimeout(610);
    const late = await dim();
    await page.waitForTimeout(700);
    out.waitingForASlowHost = { after100ms: early, after700ms: late, afterTheAnswer: await dim(), ...(await said()) };
  }

  return out;
}
