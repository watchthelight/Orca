// <wtl> project: orca | file: apps/desktop/src/lib/friends.ts | author: watchthelight </wtl>
// What the shell's friends commands give and take (src-tauri/src/friends.rs,
// docs/decisions/0014-friends-presence-and-listed-pods.md).

/** Whether friends are on, what is shown, and this computer's Orca id. */
export interface FriendsState {
  on: boolean;
  show_online: boolean;
  list_pod: boolean;
  id: string | null;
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