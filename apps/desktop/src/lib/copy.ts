// <wtl> project: orca | file: apps/desktop/src/lib/copy.ts | author: watchthelight </wtl>
// Copying to the clipboard, with its outcome. Windows can refuse a copy, and a screen that says
// "Copied" all the same leaves the listener pasting something else. Every copy button asks here
// and shows what really happened. When a copy fails, the text is selected where it stands, so
// that Ctrl+C still takes it.

/** Puts `text` on the clipboard. Resolves to whether it got there. */
export async function copyText(
  text: string,
  write: (text: string) => Promise<void> = (value) => navigator.clipboard.writeText(value),
): Promise<boolean> {
  try {
    await write(text);
    return true;
  } catch {
    return false;
  }
}

/** Selects what an element shows, for copying it by hand. */
export function selectText(element: HTMLElement | null): void {
  if (element === null) return;
  const range = document.createRange();
  range.selectNodeContents(element);
  const selection = window.getSelection();
  selection?.removeAllRanges();
  selection?.addRange(range);
}

/** How a copy button stands: nothing to say, the copy got there, or it did not. */
export type Copied = "idle" | "copied" | "failed";
