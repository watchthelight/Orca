// <wtl> project: orca | file: apps/desktop/src/lib/known.ts | author: watchthelight </wtl>
// What a screen read from the shell the last time, kept in memory for as long as the window
// lives. A screen that opens starts from what is known and so stands complete in its first
// frame; the reading it then makes puts right what changed. Without this every screen opened
// empty and its buttons and lines came in a frame or more later and pushed the rest around.
// The app reads the things below once when it starts (`warm` in App.svelte).
//
// Nothing here is written to disk, and nothing is kept that the screens do not show anyway.

const kept = new Map<string, unknown>();

/** What was last read under this name, or undefined before the first reading. */
export function known<T>(name: string): T | undefined {
  return kept.get(name) as T | undefined;
}

/** Keeps a value that was just read or just saved. */
export function know<T>(name: string, value: T): T {
  kept.set(name, value);
  return value;
}

/** Reads through `ask` and keeps the answer. A reading that fails keeps what was known. */
export async function keep<T>(name: string, ask: () => Promise<T>): Promise<T> {
  return know(name, await ask());
}

/** Forgets one name, or everything: for tests. */
export function forget(name?: string): void {
  if (name === undefined) kept.clear();
  else kept.delete(name);
}
