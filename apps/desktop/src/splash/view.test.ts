// <wtl> project: orca | file: apps/desktop/src/splash/view.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import failed from "../../fixtures/startup-failed.json";
import finished from "../../fixtures/startup-finished.json";
import loading from "../../fixtures/startup-loading.json";
import stalled from "../../fixtures/startup-stalled.json";
import { parseSnapshot, type Snapshot } from "../lib/startup";
import { failureView, splashView } from "./view";

function must(value: unknown): Snapshot {
  const snapshot = parseSnapshot(value);
  if (snapshot === null) throw new Error("the fixture was not accepted");
  return snapshot;
}

describe("splashView", () => {
  it("shows an empty bar before the first report", () => {
    expect(splashView(null)).toEqual({
      state: "loading",
      label: "Loading",
      detail: null,
      canQuit: false,
      fraction: 0,
      percent: 0,
      valueText: "Starting",
    });
  });

  it("fills the bar by the share of stages done", () => {
    expect(splashView(must(loading))).toEqual({
      state: "loading",
      label: "Loading",
      detail: null,
      canQuit: false,
      fraction: 0.5,
      percent: 50,
      valueText: "2 of 4 startup steps done",
    });
    expect(splashView(must(finished))).toMatchObject({ state: "loading", fraction: 1, percent: 100 });
  });

  it("names what it is waiting for when startup stalls, and offers a way out", () => {
    expect(splashView(must(stalled))).toEqual({
      state: "stalled",
      label: "Still loading",
      detail: "ORCA has been starting for 10 seconds and is waiting for the interface to draw itself.",
      canQuit: true,
      fraction: 0.75,
      percent: 75,
      valueText: "3 of 4 startup steps done",
    });
  });

  it("says why startup gave up, keeps the bar where it was and offers a way out", () => {
    expect(splashView(must(failed))).toEqual({
      state: "failed",
      label: "Loading stopped",
      detail: "ORCA could not start: the main window could not be opened (test input).",
      canQuit: true,
      fraction: 0.25,
      percent: 25,
      valueText: "1 of 4 startup steps done",
    });
  });

  it("reports a failure rather than a stall when it is told of both", () => {
    const both = { ...must(stalled), failed: { step: "show_main", detail: "test input" } };
    expect(splashView(both)).toMatchObject({
      state: "failed",
      label: "Loading stopped",
      detail: "ORCA could not start: the main window could not be shown (test input).",
    });
  });

  it("counts one second as one", () => {
    const one = { ...must(stalled), stalled: { stage: "page", after_ms: 1000 } };
    expect(splashView(one).detail).toBe(
      "ORCA has been starting for 1 second and is waiting for the interface to load.",
    );
  });

  // A shell newer than this page may send an id the page has no wording for. The reader is
  // still told which one, in the shell's own word.
  it("names a stage or a failed step it has no wording for by its id", () => {
    const stall = { ...must(stalled), stalled: { stage: "audio", after_ms: 12000 } };
    expect(splashView(stall).detail).toBe(
      'ORCA has been starting for 12 seconds and is waiting for the startup step "audio".',
    );
    const failure = { ...must(failed), failed: { step: "open_tray", detail: "test input" } };
    expect(splashView(failure).detail).toBe(
      'ORCA could not start: the startup step "open_tray" failed (test input).',
    );
  });
});

describe("failureView", () => {
  it("says why and keeps the last value that was really reported", () => {
    expect(failureView(must(loading), "it could not reach the application (denied)")).toEqual({
      state: "failed",
      label: "Loading stopped",
      detail: "This window lost track of startup: it could not reach the application (denied).",
      canQuit: true,
      fraction: 0.5,
      percent: 50,
      valueText: "2 of 4 startup steps done",
    });
  });

  it("shows an empty bar when nothing was ever reported", () => {
    expect(failureView(null, "no answer")).toMatchObject({ state: "failed", fraction: 0, percent: 0 });
  });
});
