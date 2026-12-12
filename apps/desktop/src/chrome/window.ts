// <wtl> project: orca | file: apps/desktop/src/chrome/window.ts | author: watchthelight </wtl>
// The window itself, for the title bar's three buttons. Outside the shell (the pages opened in a
// browser while developing) there is no window to act on, and every call here does nothing.
import { getCurrentWindow } from "@tauri-apps/api/window";

function inShell(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export async function minimize(): Promise<void> {
  if (inShell()) await getCurrentWindow().minimize();
}

export async function toggleMaximize(): Promise<void> {
  if (inShell()) await getCurrentWindow().toggleMaximize();
}

export async function close(): Promise<void> {
  if (inShell()) await getCurrentWindow().close();
}

/**
 * Calls `report` with whether the window is maximized, now and after every change of size.
 * Returns the function that stops it.
 */
export async function watchMaximized(report: (maximized: boolean) => void): Promise<() => void> {
  if (!inShell()) return () => {};
  const current = getCurrentWindow();
  const read = (): void => {
    current.isMaximized().then(report, () => {});
  };
  read();
  return current.onResized(read);
}
