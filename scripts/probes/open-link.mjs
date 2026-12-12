// <wtl> project: orca | file: scripts/probes/open-link.mjs | author: watchthelight </wtl>
//
// Shows what an orca:// link does when it is opened outside Orca.
//
// Windows starts the program that is registered for a link scheme with the address as an
// argument. The installer registers the scheme. This probe registers nothing: it starts the
// program with the address as its argument, which is all Windows does. Through the debugging
// port of a debug build it then reads what the main window shows.
//
// It tries, in this order:
//   1. a first start with a link: the link is in the code field, and no Pod was started
//   2. a second start with arguments that are no invitation link: nothing changes
//   3. a second start with a link: the field holds that link, and one copy of Orca runs
//   4. a link while this window hosts a Pod and is closed to the tray: the window is back
//      with a question, and Cancel keeps the Pod
//   5. the same, answered with End Pod: the Pod is over and the link is in the code field
//   6. the window minimized and brought back by Windows: what its page says about being seen
//   7. a second start without a link while the window is minimized: the window is back
//
// In steps 4, 6 and 7 it also asks the page whether it calls itself visible. A page hears
// nothing about its window by itself, so the shell has to tell it.
//
// Whether Windows lets the window come to the front is not looked at. A second start may pass
// that right on only when it has it, and a probe that runs in the background has not.
//
//   node scripts/probes/open-link.mjs [--exe target/debug/orca.exe] [--port 9366]
//        [--out <text file>] [--note "<what is special about this build>"]
//
// It needs a debug build with a simulated player (ORCA_DEV_PLAYER=sim, set here), and the page
// server on port 1420 unless the build has its pages inside. No other copy of Orca may run:
// this start would hand its arguments to that copy and end. Step 4 creates a Pod, so the
// program reaches the relay and the lookup service the transport is set up with.
//
// The browser profile is the probe's own, under target/probe/open-link, and is used again by
// the next run.

import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { chrome } from "../../apps/desktop/src/strings/chrome.ts";
import { home } from "../../apps/desktop/src/strings/home.ts";
import { pod as words } from "../../apps/desktop/src/strings/pod.ts";
import { inPage, mainPage, settled } from "./debug-port.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

/** Three links that are written correctly. No Pod answers to any of them. */
const LINKS = ["orca://join/K7VX4P", "orca://join/P4XV7K", "orca://join/AAAAAA"];
/** What must not count as a link: a switch, other schemes and paths, and a link with more in it. */
const NOT_LINKS = [
  "--remote-debugging-port=9999",
  "orca://open/K7VX4P",
  "https://example.org/join#K7VX4P",
  "orca://join/K7VX4P?x=1",
  'orca://join/K7VX4P" --flag',
];

function options(argv) {
  const chosen = { exe: path.join(root, "target", "debug", "orca.exe"), port: 9366, out: null, note: null };
  for (let at = 0; at < argv.length; at += 2) {
    const value = argv[at + 1];
    if (value === undefined) throw new Error(`${argv[at]} needs a value`);
    if (argv[at] === "--exe") chosen.exe = path.resolve(value);
    else if (argv[at] === "--port") chosen.port = Number(value);
    else if (argv[at] === "--out") chosen.out = path.resolve(value);
    else if (argv[at] === "--note") chosen.note = value;
    else throw new Error(`unknown option ${argv[at]}`);
  }
  return chosen;
}

/** Inside the page: the parts of the screen this probe reads. */
function shown() {
  const question = document.querySelector("dialog[open]");
  const text = (one) => one?.textContent?.trim() ?? null;
  return {
    heading: text(document.querySelector("h1")),
    field: document.querySelector("input.field")?.value ?? null,
    question:
      question === null
        ? null
        : { title: text(question.querySelector("h2")), line: text(question.querySelector("p")) },
    buttons: Array.from(document.querySelectorAll("button"), (one) => text(one)),
    visible: document.visibilityState === "visible",
  };
}

/** Inside the page: presses the button with these words, in the open question if there is one. */
function press(label) {
  const from = document.querySelector("dialog[open]") ?? document;
  const button = Array.from(from.querySelectorAll("button")).find(
    (one) =>
      !one.disabled &&
      (one.textContent.trim() === label || one.getAttribute("aria-label") === label),
  );
  button?.click();
  return button !== undefined;
}

/** Inside the page: types into the one field of the screen. */
function type(text) {
  const field = document.querySelector("input.field");
  if (field === null) return false;
  field.value = text;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  return true;
}

/** Inside the page: the Pod this window is in, as the shell reports it. */
async function pod() {
  const view = await window.__TAURI_INTERNALS__.invoke("pod_view");
  return view === null ? null : { role: view.role, stage: view.stage };
}

/**
 * Asks Windows about the program's window with the title Orca: "shown", "minimized" or
 * "hidden". With restore set, a minimized window is put back first, as a click on its taskbar
 * button would. The program holds a second window without a size, through which a second
 * start hands over its arguments, so the windows are gone through one by one.
 */
function orcaWindow(pid, restore = false) {
  const script = [
    "Add-Type -Namespace Probe -Name Win -MemberDefinition @'",
    "public delegate bool Each(System.IntPtr window, System.IntPtr extra);",
    '[DllImport("user32.dll")] public static extern bool EnumWindows(Each each, System.IntPtr extra);',
    '[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr window);',
    '[DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr window);',
    '[DllImport("user32.dll")] public static extern bool ShowWindowAsync(System.IntPtr window, int how);',
    '[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr window, out uint process);',
    '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(System.IntPtr window, System.Text.StringBuilder text, int size);',
    "'@",
    "$found = @{ window = [System.IntPtr]::Zero }",
    "$each = [Probe.Win+Each] {",
    "  param($window, $extra)",
    "  $owner = 0",
    "  [void][Probe.Win]::GetWindowThreadProcessId($window, [ref]$owner)",
    `  if ($owner -eq ${pid}) {`,
    "    $text = New-Object System.Text.StringBuilder 64",
    "    [void][Probe.Win]::GetWindowText($window, $text, $text.Capacity)",
    "    if ($text.ToString() -eq 'Orca') { $found.window = $window }",
    "  }",
    "  $true",
    "}",
    "[void][Probe.Win]::EnumWindows($each, [System.IntPtr]::Zero)",
    "$window = $found.window",
    // 9 is SW_RESTORE.
    restore ? "if ([Probe.Win]::IsIconic($window)) { [void][Probe.Win]::ShowWindowAsync($window, 9); Start-Sleep -Milliseconds 800 }" : "",
    "if (-not [Probe.Win]::IsWindowVisible($window)) { 'hidden' }",
    "elseif ([Probe.Win]::IsIconic($window)) { 'minimized' }",
    "else { 'shown' }",
  ].join("\n");
  const packed = Buffer.from(script, "utf16le").toString("base64");
  const asked = spawnSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-EncodedCommand", packed], {
    encoding: "utf8",
  });
  return asked.stdout.trim();
}

/** How many copies of the program run. */
function copies(exe) {
  const listed = spawnSync("tasklist", ["/FI", `IMAGENAME eq ${path.basename(exe)}`, "/FO", "CSV", "/NH"], {
    encoding: "utf8",
  });
  return listed.stdout.split(/\r?\n/).filter((line) => line.startsWith('"')).length;
}

async function main() {
  const chosen = options(process.argv.slice(2));
  if (!existsSync(chosen.exe)) throw new Error(`${chosen.exe} is not built`);
  if (copies(chosen.exe) !== 0) throw new Error("a copy of Orca runs already: close it first");

  const profile = path.join(root, "target", "probe", "open-link", "profile");
  mkdirSync(profile, { recursive: true });
  const env = {
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: profile,
    ORCA_DEV_DEBUG_PORT: String(chosen.port),
    ORCA_DEV_PLAYER: "sim",
  };
  // This probe is about the one copy that runs, so the switch for several is left off.
  for (const name of ["ORCA_DEV_MANY", "ORCA_DEV_LAB", "ORCA_DEV_NET_LOG"]) delete env[name];

  /** A second start, as Windows would make one for an opened link. It ends by itself. */
  function again(args) {
    const began = Date.now();
    const run = spawnSync(chosen.exe, args, { env, stdio: "ignore", timeout: 30_000 });
    return { code: run.status, ms: Date.now() - began };
  }

  const taken = new Date().toISOString().replace(/\.\d+Z$/, "Z");
  const child = spawn(chosen.exe, [LINKS[0]], { env, stdio: "ignore" });
  const lines = [];
  let held = true;
  function record(line, good) {
    lines.push(`  ${good ? "held" : "FAILED"}: ${line}`);
    held &&= good;
  }

  try {
    const page = await mainPage(chosen.port);
    await settled(page.socket);
    const see = () => inPage(page.socket, shown);
    /** Waits until the screen fits, and gives it back as it then is. */
    async function until(fits, patience = 20_000) {
      let now = await see();
      for (let waited = 0; !fits(now) && waited < patience; waited += 200) {
        await sleep(200);
        now = await see();
      }
      return now;
    }

    // 1. A profile without a name is asked for one first, as it is before any Pod.
    let now = await until((screen) => screen.heading !== null);
    if (now.heading === words.nameTitle) {
      await inPage(page.socket, type, "Probe");
      await inPage(page.socket, press, words.nameContinue);
      now = await until((screen) => screen.heading === words.joinTitle);
    }
    record(
      `started with ${LINKS[0]}: the screen is "${now.heading}", its field holds "${now.field}", ` +
        `and the shell reports ${(await inPage(page.socket, pod)) === null ? "no Pod" : "a Pod"}`,
      now.heading === words.joinTitle && now.field === LINKS[0] && (await inPage(page.socket, pod)) === null,
    );

    // 2.
    let second = again(NOT_LINKS);
    await sleep(1500);
    now = await see();
    record(
      `a second start with ${NOT_LINKS.length} arguments that are no invitation link ended with code ` +
        `${second.code} after ${second.ms} ms: the field holds "${now.field}", ${copies(chosen.exe)} copy runs`,
      second.code === 0 && now.field === LINKS[0] && copies(chosen.exe) === 1,
    );

    // 3.
    second = again([LINKS[1]]);
    now = await until((screen) => screen.field === LINKS[1], 8000);
    record(
      `a second start with ${LINKS[1]} ended with code ${second.code} after ${second.ms} ms: ` +
        `the field holds "${now.field}", ${copies(chosen.exe)} copy runs, and the shell reports ` +
        `${(await inPage(page.socket, pod)) === null ? "no Pod" : "a Pod"}`,
      second.code === 0 && now.field === LINKS[1] && copies(chosen.exe) === 1,
    );

    // 4. Host a Pod, close the window to the tray, then open a link.
    await inPage(page.socket, press, words.back);
    await until((screen) => screen.buttons.includes(home.create));
    await inPage(page.socket, press, home.create);
    let hosting = null;
    for (let waited = 0; hosting === null && waited < 60_000; waited += 500) {
      await sleep(500);
      hosting = await inPage(page.socket, pod);
    }
    await inPage(page.socket, press, chrome.close);
    let away = false;
    for (let waited = 0; !away && waited < 8000; waited += 500) {
      await sleep(500);
      away = orcaWindow(child.pid) === "hidden";
    }
    const says = (screen) => (screen.visible ? "visible" : "hidden");
    const inTray = says(await until((screen) => !screen.visible, 3000));
    second = again([LINKS[2]]);
    now = await until((screen) => screen.question !== null && screen.visible, 8000);
    const back = orcaWindow(child.pid) === "shown";
    record(
      `hosting a Pod (${hosting?.stage ?? "none"}) with the window ${away ? "closed to the tray" : "still shown"} ` +
        `(its page calls itself ${inTray}), a second start with ${LINKS[2]} ended with code ${second.code}: ` +
        `the window is ${back ? "shown again" : "still hidden"}, its page calls itself ${says(now)}, and it asks ` +
        `"${now.question?.title}" with the line "${now.question?.line}"`,
      hosting !== null &&
        away &&
        inTray === "hidden" &&
        second.code === 0 &&
        back &&
        now.visible &&
        now.question?.title === words.linkTitle("host"),
    );
    await inPage(page.socket, press, words.cancel);
    now = await until((screen) => screen.question === null, 5000);
    let after = await inPage(page.socket, pod);
    record(
      `answered with "${words.cancel}": the question is ${now.question === null ? "gone" : "still there"} ` +
        `and the shell reports ${after === null ? "no Pod" : `the Pod (${after.stage})`}`,
      now.question === null && after !== null,
    );

    // 5.
    second = again([LINKS[2]]);
    await until((screen) => screen.question !== null, 8000);
    await inPage(page.socket, press, words.linkConfirm("host"));
    now = await until((screen) => screen.heading === words.joinTitle && screen.field === LINKS[2]);
    after = await inPage(page.socket, pod);
    record(
      `the same link again, answered with "${words.linkConfirm("host")}": the screen is "${now.heading}", ` +
        `its field holds "${now.field}", and the shell reports ${after === null ? "no Pod" : "a Pod"}`,
      now.heading === words.joinTitle && now.field === LINKS[2] && after === null,
    );

    // 6. Minimized, then put back by Windows.
    await inPage(page.socket, press, chrome.minimize);
    let down = says(await until((screen) => !screen.visible, 5000));
    let state = orcaWindow(child.pid);
    const restored = orcaWindow(child.pid, true);
    now = await until((screen) => screen.visible, 5000);
    record(
      `the window ${state}: its page calls itself ${down}. Put back by Windows, the window is ${restored} ` +
        `and its page calls itself ${says(now)}`,
      state === "minimized" && down === "hidden" && restored === "shown" && now.visible,
    );

    // 7. Minimized again, then a second start without a link.
    await inPage(page.socket, press, chrome.minimize);
    down = says(await until((screen) => !screen.visible, 5000));
    state = orcaWindow(child.pid);
    second = again([]);
    now = await until((screen) => screen.visible, 5000);
    const up = orcaWindow(child.pid);
    record(
      `the window ${state} again (its page calls itself ${down}), a second start without a link ended with ` +
        `code ${second.code}: the window is ${up}, its page calls itself ${says(now)}, and the field still ` +
        `holds "${now.field}"`,
      state === "minimized" && down === "hidden" && second.code === 0 && up === "shown" && now.visible &&
        now.field === LINKS[2],
    );
  } finally {
    child.kill();
  }

  const head = [];
  if (chosen.out !== null) {
    const name = path.relative(root, chosen.out).replaceAll("\\", "/");
    head.push(`<wtl> project: orca | file: ${name} | author: watchthelight </wtl>`);
  }
  head.push(`taken: ${taken}`);
  head.push(`program: ${path.relative(root, chosen.exe).replaceAll("\\", "/")}`);
  if (chosen.note !== null) head.push(`build: ${chosen.note}`);
  head.push("links were handed over as Windows does it, as an argument of a new start (scripts/probes/open-link.mjs)");
  const text = `${[...head, ...lines].join("\n")}\n`;
  if (chosen.out !== null) {
    mkdirSync(path.dirname(chosen.out), { recursive: true });
    writeFileSync(chosen.out, text);
  }
  process.stdout.write(text);
  if (!held) process.exitCode = 1;
}

main().then(
  () => process.exit(process.exitCode ?? 0),
  (error) => {
    console.error(`open-link: ${error.message}`);
    process.exit(1);
  },
);
