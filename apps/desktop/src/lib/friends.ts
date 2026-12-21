// <wtl> project: orca | file: apps/desktop/src/lib/friends.ts | author: watchthelight </wtl>
// What the shell's friends commands give and take (crates/app/src/friends.rs,
// docs/decisions/0014-friends-presence-and-listed-pods.md).

/** Whether friends are on, what is shown, and this computer's Orca id. */
export interface FriendsState {
  on: boolean;
  show_online: boolean;
  list_pod: boolean;
  /** "Keep our time together" (2.1): the service keeps it for friends who both turned it on. */
  share_stats: boolean;
  id: string | null;
  /** Whether the person ever chose, on or off (crates/app/src/friends.rs). */
  chosen: boolean;
}

/** Someone as the report service names them. */
export interface Person {
  id: string;
  name: string;
  hue: number;
  has_picture: boolean;
}

/** Time together, counted on this computer only. */
export interface Together {
  listened_ms: number;
  pods: number;
  tracks: number;
  first_ms: number;
  last_ms: number;
}

export interface Hosting {
  provider: string;
  people: number;
  seats: number;
}

export interface Friend extends Person {
  since_ms: number;
  online: boolean;
  hosting: Hosting | null;
  together: Together | null;
  /** The friend turned "Keep our time together" on. */
  shares_stats?: boolean;
  /** When the two last shared a Pod, as the service kept it. */
  last_together_ms?: number | null;
  /** Days in a row together, as the service keeps it while both share stats. */
  streak?: number;
  /** The same, and songs both loved, as this computer counted them. */
  local_streak?: number;
  local_loved?: number;
}

/** Time together with one friend, as the service keeps it while both share stats. */
export interface SharedStats {
  shared: boolean;
  listened_ms: number;
  pods: number;
  first_ms: number | null;
  last_ms: number | null;
  tracks: { title: string; artist: string; ms: number }[];
  artists: { artist: string; ms: number }[];
  loved: number;
  streak: number;
  longest: number;
}

/** One friend's page: the service's numbers, and this computer's own count. */
export interface FriendStats {
  shared: SharedStats | null;
  local: Together | null;
  local_streak: number;
  local_longest: number;
  local_loved: number;
}

/** The Friends tab's header. `local` says the numbers are this computer's own count. */
export interface FriendsSummary {
  month: string;
  pod_ms: number;
  most: { id: string; name: string; ms: number } | null;
  local: boolean;
}

export interface FriendsPage {
  friends: Friend[];
  incoming: Person[];
  outgoing: Person[];
}

export interface FriendCode {
  code: string;
  expires_ms: number;
}

/** What became of asking someone to be friends: a request went out (or was out already), or
 *  the two are friends, because they were before or because the other one had asked first. */
export type Asked = "sent" | "friends";

/** What the Friends screen asks for. The app gives it the shell's commands. */
export interface FriendsDesk {
  state: () => Promise<FriendsState>;
  list: () => Promise<FriendsPage>;
  code: () => Promise<FriendCode>;
  ask: (by: { code?: string; id?: string }) => Promise<Asked>;
  answer: (id: string, accept: boolean) => Promise<void>;
  remove: (id: string) => Promise<void>;
  /** One friend's time together (2.1). */
  stats?: (id: string) => Promise<FriendStats>;
  /** This month's Pod time and the friend of the month (2.1). */
  summary?: () => Promise<FriendsSummary>;
}

/** What Settings asks about the friends choices. The app gives it the shell's commands; the
 *  design laboratory hands in its own. */
export interface FriendSettingsDesk {
  state: () => Promise<FriendsState>;
  set: (choice: {
    on: boolean;
    showOnline: boolean;
    listPod: boolean;
    shareStats?: boolean;
    name: string;
    hue: number;
  }) => Promise<FriendsState>;
  forget: () => Promise<void>;
}

/** A date as the friends list shows it: "15 Dec 2026". */
export function dayOf(ms: number): string {
  return new Date(ms).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
}

/** A Pod on the public list under Join a Pod. */
export interface ListedPod {
  host: Person;
  provider: string;
  people: number;
  seats: number;
  friend: boolean;
}

/** Hours and minutes, from milliseconds: "3 h 20 min", "45 min", "under a minute". */
export function hoursOf(ms: number): string {
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 1) return "under a minute";
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) return `${rest} min`;
  return rest === 0 ? `${hours} h` : `${hours} h ${rest} min`;
}

/** A friend code as typed: letters only, upper case, at most eight. */
export function cleanCode(typed: string): string {
  return typed
    .toUpperCase()
    .replace(/[^A-Z]/g, "")
    .slice(0, 8);
}
/** How a change to the friends, and the fresh read of the list after it, turned out. */
export interface Outcome<Page> {
  /** The change itself went through. */
  done: boolean;
  /** Why it did not, as it was thrown, or null. */
  failure: unknown;
  /** The list as read after the change, or null when it was not read. */
  page: Page | null;
  /** The change went through, but the list could not be read again and is older than it. */
  stale: boolean;
}

/**
 * Makes a change and then reads the list again. The two are told apart: a request that was
 * sent stays sent when the read after it fails, and only then is the list called stale.
 */
export async function changeThenRead<Page>(
  change: () => Promise<unknown>,
  read: () => Promise<Page>,
): Promise<Outcome<Page>> {
  try {
    await change();
  } catch (failure) {
    return { done: false, failure, page: null, stale: false };
  }
  try {
    return { done: true, failure: null, page: await read(), stale: false };
  } catch {
    return { done: true, failure: null, page: null, stale: true };
  }
}

/**
 * What taking back a request comes to, read from the list as it is now. The service has one
 * call for taking back a request and for ending a friendship. On a list that is older than
 * their yes, "Cancel request" would end the friendship it was meant to prevent, so the list is
 * read first: "cancel" when the request is still out, "friends" when they have accepted, and
 * "gone" when there is neither a request nor a friendship.
 */
export function cancelOf(page: FriendsPage, id: string): "cancel" | "friends" | "gone" {
  if (page.outgoing.some((person) => person.id === id)) return "cancel";
  return page.friends.some((friend) => friend.id === id) ? "friends" : "gone";
}

/**
 * The friends whose line is not what it was in the reading before: online or not, hosting or
 * not, and how full the Pod is. They are marked for a moment where they stand
 * (screens/Friends.svelte). A first reading marks nobody, and neither does somebody who is
 * new in the list: only a change in a row that was already on show is pointed out.
 */
export function changedFriends(before: FriendsPage | null, next: FriendsPage): string[] {
  if (before === null) return [];
  const lineOf = (friend: Friend): string => {
    const hosting = friend.hosting;
    return `${friend.online}|${hosting === null ? "" : `${hosting.provider} ${hosting.people} ${hosting.seats}`}`;
  };
  const was = new Map(before.friends.map((friend) => [friend.id, lineOf(friend)]));
  return next.friends
    .filter((friend) => was.has(friend.id) && was.get(friend.id) !== lineOf(friend))
    .map((friend) => friend.id);
}
