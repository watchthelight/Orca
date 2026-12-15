// <wtl> project: orca | file: apps/desktop/src/lib/chat.ts | author: watchthelight </wtl>
// What the chat field and the list of lines do around a send and a new line (pod/Chat.svelte).
// A send takes a moment to be answered, and the listener goes on typing meanwhile: what was
// typed after the send stays.

/**
 * What stays in the field once the line `sent` got through. `sent` is the field as it was when
 * the line went out, `field` is the field now. Only the line that went is taken away: what was
 * typed behind it meanwhile stays, and a field that was written anew is left as it is.
 */
export function afterSent(field: string, sent: string): string {
  if (field.trim() === sent.trim()) return "";
  if (sent !== "" && field.startsWith(sent)) return field.slice(sent.length).trimStart();
  return field;
}

/** How near the end of the list, in pixels, counts as reading the newest lines. */
const NEAR_END = 48;

/** Whether a list scrolled like this shows its end, so a new line may pull it along. */
export function atEnd(list: { scrollTop: number; scrollHeight: number; clientHeight: number }): boolean {
  return list.scrollHeight - list.scrollTop - list.clientHeight <= NEAR_END;
}

/** The most new lines the chat button counts out. Past that it says so many "and more". */
export const UNREAD_MOST = 9;

/** What the chat button's count says for this many new lines: "3", and "9+" from ten on.
 * Nothing for none. */
export function unreadLabel(count: number): string {
  if (!Number.isFinite(count) || count < 1) return "";
  return count > UNREAD_MOST ? `${UNREAD_MOST}+` : String(Math.floor(count));
}
