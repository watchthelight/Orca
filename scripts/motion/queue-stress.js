// <wtl> project: orca | file: scripts/motion/queue-stress.js | author: watchthelight </wtl>
// Puts the queue of the design laboratory through what two listeners do to it at once, and
// returns what was read from the page: where the carried row was drawn against the pointer,
// what was sent, what the list said afterwards. Run through the Playwright MCP tool
// (browser_run_code_unsafe with this file) with the development server on port 1420. The
// laboratory's Pod answers late (`lag`) and can refuse (`refuse`, or only the nth command with
// `refuse=move:2`), and `window.__lab` acts as
// the other listener. Nothing here is a real Pod: every result is Passed simulation at best.
async (page) => {
  const BASE = "http://localhost:1420/";
  const out = {};

  async function open(query) {
    await page.setViewportSize({ width: 1100, height: 740 });
    // The queue is on show, whatever an earlier look at the laboratory left behind.
    await page.addInitScript(() => localStorage.setItem("orca.queue-hidden", "0"));
    await page.goto(`${BASE}?${query}`);
    // A headless page that is not in front draws about two frames a second, and then nothing
    // that is read from a drag or a transition here means anything.
    await page.bringToFront();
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
  // How many frames the page draws in half a second. Under about twenty the readings of the
  // drag, the edge scroll and the waiting dim below are not to be used.
  out.framesInHalfASecond = await page.evaluate(
    () =>
      new Promise((resolve) => {
        let frames = 0;
        const from = performance.now();
        const tick = () => {
          frames += 1;
          if (performance.now() - from < 500) requestAnimationFrame(tick);
          else resolve(frames);
        };
        requestAnimationFrame(tick);
        setTimeout(() => resolve(frames), 1500);
      }),
  );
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

  // 12. Two moves of one row in quick succession. The host takes the first and refuses the
  // second. Nothing may be said that names a place the row never had, and what is said in the
  // end is the place the host gave it.
  await open("lab=playing&queue=8&lag=300&refuse=move:2");
  {
    const before = await ids();
    const row = before[3];
    await page.evaluate(() => {
      window.__lines = [];
      const live = document.querySelector(".queue [aria-live]");
      new MutationObserver(() => {
        const text = live.textContent.trim();
        if (text !== "" && window.__lines.at(-1) !== text) window.__lines.push(text);
      }).observe(live, { childList: true, characterData: true, subtree: true });
    });
    await page.locator(`[data-upcoming][data-id="${row}"] .row__main`).focus();
    await page.keyboard.down("Alt");
    await page.keyboard.press("ArrowUp");
    await page.waitForTimeout(60);
    await page.keyboard.press("ArrowUp");
    await page.keyboard.up("Alt");
    await page.waitForTimeout(2600);
    const after = await ids();
    out.twoMovesSecondRefused = {
      stoodAt: 4,
      askedFor: [3, 2],
      standsAt: after.indexOf(row) + 1,
      everySaid: await page.evaluate(() => window.__lines),
      sent: await sent(),
      notice: (await said()).notice,
    };
  }

  // 13. Somebody else carries a row one place down. The two orders say only that two
  // neighbours changed places, so both are named and neither as the one that moved, and a row
  // carried further is still named alone.
  await open("lab=playing&queue=8");
  {
    const before = await ids();
    const title = (id) =>
      page.evaluate(
        (id) => document.querySelector(`[data-upcoming][data-id="${id}"] .row__title`)?.textContent?.trim() ?? "",
        id,
      );
    const upper = await title(before[2]);
    const lower = await title(before[3]);
    await page.evaluate(
      ([item, after]) => window.__lab.other({ do: "move", item, place: { at: "after", item: after } }, 1),
      [before[2], before[3]],
    );
    await page.waitForTimeout(500);
    const swap = await said();
    const washed = await page.evaluate(
      () => Array.from(document.querySelectorAll("[data-upcoming].row--fresh"), (row) => row.dataset.id),
    );
    const then = await ids();
    const far = await title(then[1]);
    await page.evaluate(
      ([item, after]) => window.__lab.other({ do: "move", item, place: { at: "after", item: after } }, 1),
      [then[1], then[5]],
    );
    await page.waitForTimeout(500);
    out.otherSwapsNeighbours = {
      carriedDown: upper,
      passed: lower,
      live: swap.live,
      rowsMarked: washed.length,
      thenCarriedFar: far,
      liveAfterTheFarMove: (await said()).live,
    };
  }

  // 14 to 20. The same Pod as the engine of a guest shows it (`ahead=1`): this side's changes
  // are drawn into the view before the host has answered, and a refused one falls back. What
  // falls back was never the host's, so nothing may be said about it and no row marked. Each
  // case runs twice, with the answer reaching the page after the view that follows from it
  // and before it, since the shell promises neither order.
  const listen = () =>
    page.evaluate(() => {
      window.__lines = [];
      window.__marked = new Set();
      const live = document.querySelector(".queue [aria-live]");
      new MutationObserver(() => {
        const text = live.textContent.trim();
        if (text !== "" && window.__lines.at(-1) !== text) window.__lines.push(text);
      }).observe(live, { childList: true, characterData: true, subtree: true });
      new MutationObserver(() => {
        for (const row of document.querySelectorAll("[data-upcoming].row--fresh")) window.__marked.add(row.dataset.id);
      }).observe(document.querySelector(".queue"), { attributes: true, attributeFilter: ["class"], subtree: true });
    });
  const heard = () => page.evaluate(() => ({ everySaid: window.__lines, rowsEverMarked: window.__marked.size }));
  const altUp = async (row, times) => {
    await page.locator(`[data-upcoming][data-id="${row}"] .row__main`).focus();
    await page.keyboard.down("Alt");
    for (let step = 0; step < times; step += 1) {
      await page.keyboard.press("ArrowUp");
      await page.waitForTimeout(60);
    }
    await page.keyboard.up("Alt");
  };
  for (const answer of ["last", "first"]) {
    const ahead = `ahead=1&answer=${answer}`;
    const seen = {};

    await open(`lab=playing&queue=8&lag=300&refuse=move:2&${ahead}`);
    {
      const before = await ids();
      await listen();
      await altUp(before[3], 2);
      await page.waitForTimeout(150);
      const drawnAt = (await ids()).indexOf(before[3]) + 1;
      await page.waitForTimeout(2400);
      seen.twoMovesSecondRefused = {
        stoodAt: 4,
        drawnAtWhileWaiting: drawnAt,
        standsAt: (await ids()).indexOf(before[3]) + 1,
        ...(await heard()),
      };
    }

    await open(`lab=playing&queue=8&lag=300&refuse=move&${ahead}`);
    {
      const before = await ids();
      await listen();
      await altUp(before[3], 1);
      await page.waitForTimeout(1800);
      seen.oneStepRefused = { standsAt: (await ids()).indexOf(before[3]) + 1, ...(await heard()) };
    }

    await open(`lab=playing&queue=8&lag=300&refuse=remove&${ahead}`);
    {
      const before = await ids();
      await listen();
      // A row the other listener added, so that its coming back could read as an add of theirs.
      await page.locator(`[data-upcoming][data-id="${before[1]}"] .row__main`).focus();
      await page.keyboard.press("Delete");
      await page.waitForTimeout(150);
      const goneWhileWaiting = !(await ids()).includes(before[1]);
      await page.waitForTimeout(1700);
      seen.refusedRemove = {
        goneWhileWaiting,
        backAt: (await ids()).indexOf(before[1]) + 1,
        ...(await heard()),
      };
    }

    await open(`lab=playing&queue=8&lag=300&refuse=add&${ahead}`);
    {
      await listen();
      await page.evaluate(() => {
        const lab = window.__lab;
        void lab.send({ do: "add", tracks: [lab.track(9)], place: { at: "end" } });
      });
      await page.waitForTimeout(150);
      const rowsWhileWaiting = (await ids()).length;
      await page.waitForTimeout(1700);
      seen.refusedAdd = { rowsWhileWaiting, rowsAfter: (await ids()).length, ...(await heard()) };
    }

    for (const refused of [false, true]) {
      await open(`lab=playing&queue=8&lag=300&${refused ? "refuse=clear&" : ""}${ahead}`);
      await listen();
      await page.getByRole("button", { name: "Clear queue" }).click();
      await page.getByRole("button", { name: "Clear queue" }).click();
      await page.waitForTimeout(150);
      const rowsWhileWaiting = (await ids()).length;
      await page.waitForTimeout(1700);
      seen[refused ? "refusedClear" : "ownClear"] = {
        rowsWhileWaiting,
        rowsAfter: (await ids()).length,
        ...(await heard()),
      };
    }

    await open(`lab=playing&queue=8&lag=300&${ahead}`);
    {
      const before = await ids();
      await listen();
      await altUp(before[3], 1);
      await page.waitForTimeout(80);
      // The other listener adds while this side's move waits for its answer.
      await page.evaluate(() => {
        const lab = window.__lab;
        lab.other({ do: "add", tracks: [lab.track(9)], place: { at: "end" } }, 1);
      });
      await page.waitForTimeout(1900);
      seen.otherAddsWhileMineWaits = { standsAt: (await ids()).indexOf(before[3]) + 1, ...(await heard()) };
    }

    out[`aheadOfTheHost_answer_${answer}`] = seen;
  }

  // This side's own shuffle needs no telling. Another listener's, right after it, does: one
  // answered shuffle of this side covers one new order, and a refused one covers none.
  for (const [name, refuse] of [["shuffleThenTheOthers", ""], ["refusedShuffleThenTheOthers", "&refuse=shuffle"]]) {
    await open(`lab=playing&queue=8&lag=200${refuse}`);
    const before = (await ids()).join();
    await listen();
    await page.getByRole("button", { name: "Shuffle" }).click();
    await page.waitForTimeout(700);
    const mine = (await ids()).join();
    const first = await heard();
    await listen();
    await page.evaluate(() => window.__lab.other({ do: "shuffle" }, 1));
    await page.waitForTimeout(500);
    out[name] = {
      mineChangedTheOrder: mine !== before,
      saidAfterMine: first.everySaid,
      theirsChangedTheOrder: (await ids()).join() !== mine,
      saidAfterTheirs: (await heard()).everySaid,
    };
  }

  return out;
}
