// <wtl> project: orca | file: apps/desktop/src/lib/events.ts | author: watchthelight </wtl>
// What the shell tells the main window without being asked. Outside the shell (the pages opened
// in a browser while developing) nothing is ever told.
import { listen } from "@tauri-apps/api/event";
import type { PodView, Refusal, Telemetry } from "./pod";

function inShell(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

async function hear<T>(event: string, report: (payload: T) => void): Promise<() => void> {
  if (!inShell()) return () => {};
  return listen<T>(event, (heard) => report(heard.payload));
}

/** Every change of the Pod this window is in. */
export function onPodView(report: (view: PodView) => void): Promise<() => void> {
  return hear("pod-view", report);
}

/** The inspector's numbers, about once a second. */
export function onTelemetry(report: (telemetry: Telemetry) => void): Promise<() => void> {
  return hear("pod-telemetry", report);
}

/** An invitation link was opened outside Orca while it runs. `takeInvitation` has it. */
export function onInvitationOpened(report: () => void): Promise<() => void> {
  return hear<null>("invitation-opened", report);
}

/** Somebody chose Quit on the tray icon while this window is in a Pod. */
export function onQuitAsked(report: () => void): Promise<() => void> {
  return hear<null>("quit-asked", report);
}

/**
 * The window was asked to close during a Pod, for the first time in this run. The shell left
 * it open. Closing it again sends it to the tray.
 */
export function onCloseAsked(report: () => void): Promise<() => void> {
  return hear<null>("close-asked", report);
}

/** Somebody chose Leave Pod or End Pod on the tray icon. */
export function onLeaveAsked(report: () => void): Promise<() => void> {
  return hear<null>("leave-asked", report);
}

/** How far an update install has come (crates/app/src/update.rs). */
export interface UpdateProgress {
  step: "downloading" | "verifying" | "installing" | "restarting";
  received: number;
  /** The size the release page announced, or null when it did not. */
  total: number | null;
}

/** Each step of an update install, and the download as it comes in. */
export function onUpdateProgress(report: (progress: UpdateProgress) => void): Promise<() => void> {
  return hear("update-progress", report);
}

/** The Pod refused what was asked for on the tray icon. */
export function onPodRefused(report: (refusal: Refusal) => void): Promise<() => void> {
  return hear("pod-refused", report);
}
