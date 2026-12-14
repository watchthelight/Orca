// <wtl> project: orca | file: apps/desktop/src/strings/strings.test.ts | author: watchthelight </wtl>
// Two things are held here. The pages' wording covers exactly the ids the shell can send (the
// Rust tests hold the shell to the same list), and the text written straight into the two HTML
// pages, which is on screen before any script runs, is the text in strings/.
import { describe, expect, it } from "vitest";
import ids from "../../fixtures/startup-ids.json";
import indexPage from "../../index.html?raw";
import splashPage from "../../splash.html?raw";
import { brand } from "./brand";
import { intro } from "./intro";
import licenseFile from "../../../../LICENSE?raw";
import { players } from "./players";
import { pod } from "./pod";
import { settings } from "./settings";
import { failureWords, knownFailures, knownStages, stageWords, startup } from "./startup";

/** The text inside the first element whose opening tag contains `marker`. */
function textOf(page: string, marker: string): string {
  const at = page.indexOf(marker);
  if (at < 0) throw new Error(`the page has nothing marked ${marker}`);
  const open = page.indexOf(">", at);
  const close = page.indexOf("<", open);
  return page
    .slice(open + 1, close)
    .trim()
    .replaceAll("&copy;", "\u00a9");
}

/** The value of `name` on the first element whose opening tag contains `marker`. */
function attributeOf(page: string, marker: string, name: string): string {
  const at = page.indexOf(marker);
  if (at < 0) throw new Error(`the page has nothing marked ${marker}`);
  const tag = page.slice(page.lastIndexOf("<", at), page.indexOf(">", at));
  const found = new RegExp(`\\b${name}="([^"]*)"`).exec(tag);
  if (found === null) throw new Error(`the element marked ${marker} has no ${name}`);
  return found[1] ?? "";
}

describe("the wording for what the shell reports", () => {
  it("covers every stage the shell has, and no other", () => {
    expect(knownStages).toEqual(ids.stages);
  });

  it("covers every step startup can fail at, and no other", () => {
    expect(knownFailures).toEqual(ids.failed_steps);
  });

  it("is different for every stage", () => {
    const done = ids.stages.map((id) => stageWords(id).done);
    const waiting = ids.stages.map((id) => stageWords(id).waitingFor);
    expect(new Set(done).size).toBe(ids.stages.length);
    expect(new Set(waiting).size).toBe(ids.stages.length);
  });

  it("is different for every failed step", () => {
    const words = ids.failed_steps.map(failureWords);
    expect(new Set(words).size).toBe(ids.failed_steps.length);
  });
});

describe("the text written into the pages", () => {
  it("names the product in both window titles", () => {
    expect(textOf(splashPage, "<title")).toBe(brand.name);
    expect(textOf(indexPage, "<title")).toBe(brand.name);
  });

  it("is the brand's on the loading window", () => {
    expect(textOf(splashPage, 'class="splash__name"')).toBe(brand.name);
    expect(textOf(splashPage, 'class="splash__copyright"')).toBe(brand.copyright);
  });

  it("is what the loading window's script would draw before the first report", () => {
    expect(textOf(splashPage, 'id="label"')).toBe(startup.loading);
    expect(attributeOf(splashPage, 'id="bar"', "aria-valuetext")).toBe(startup.starting);
    expect(textOf(splashPage, 'id="quit"')).toBe(startup.close);
  });
});

describe("the Pod's words", () => {
  it("says what the queue total counts", () => {
    expect(pod.summary(1, 4)).toBe("Up next: 1 track, 4 min");
    expect(pod.summary(3, 12)).toBe("Up next: 3 tracks, 12 min");
  });

  it("says waiting once on the invitation, at the bottom", () => {
    expect(pod.emptySeat.toLowerCase()).not.toContain("wait");
    expect(pod.waitingForFriend.toLowerCase()).toContain("waiting");
  });

  it("speaks of the listener's track, not of what a player holds", () => {
    const lines = [pod.preview("Spotify"), pod.loadFailures.other, players.presence.running];
    for (const line of lines) {
      expect(line).not.toMatch(/excerpt|\bholds?\b|media session/i);
    }
  });

  it("names a row's buttons with the track, so that no two buttons of a queue sound alike", () => {
    expect(pod.removeOf("Low tide")).toBe("Remove Low tide");
    expect(pod.moveToTopOf("Low tide")).toBe("Move Low tide to top");
    expect(pod.removeOf('He said "hi"')).toBe('Remove He said "hi"');
  });

  it("reads the volume as words a screen reader says well", () => {
    expect(pod.volumeValue(49.6)).toBe("50 percent");
  });
});

describe("the license About names", () => {
  it("is the one the LICENSE file of this version is titled", () => {
    const title = /^# (.+)$/m.exec(licenseFile)?.[1];
    expect(title).toBeDefined();
    expect(settings.licenseOf).toBe(title);
  });
});

describe("the question before an update during a Pod", () => {
  it("says on the button who is affected: a host ends the Pod, a guest leaves it", () => {
    expect(settings.updateEndsPodYes).toMatch(/^End Pod/);
    expect(settings.updateLeavesPodYes).toMatch(/^Leave Pod/);
    expect(settings.updateEndsPod).toContain("everyone");
    expect(settings.updateLeavesPod).toContain("goes on without you");
  });
});

describe("the intro's page for the sky", () => {
  it("does not point at a field the page does not have", () => {
    // Settings has a field for a place under its button. This page has none.
    for (const reason of ["off", "unavailable", "anything else"]) {
      expect(intro.skyFailed(reason)).not.toMatch(/below/i);
      expect(intro.skyFailed(reason)).toMatch(/Settings/);
    }
    expect(settings.skyLocateFailed("off")).toMatch(/below/);
  });

  it("says what is read, when, where it stays and that it goes nowhere", () => {
    expect(intro.skyNote).toMatch(/latitude and longitude/);
    expect(intro.skyNote).toMatch(/once, when you press the button/);
    expect(intro.skyNote).toMatch(/stay on this computer/);
    expect(intro.skyNote).toMatch(/never sent anywhere/);
  });
});
