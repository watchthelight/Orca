// <wtl> project: orca | file: scripts/ab/extra/pod.mjs | author: watchthelight </wtl>
// Views of the Pod's people row, the stage's trouble line and the card at the end of a Pod,
// for scripts/ab/reference.mjs (`--states extra`, or by name). The names are the ones the Rust
// interface's laboratory gives the same views (crates/interface/src/lab/podrow.rs), so each
// picture of 2.5.6 lies under the picture of the native interface.
//
// A view that 2.5.6's laboratory has a wish for is its lab string (`playing&offer=1`); one that
// a person presses their way to is a lab state and the presses. The wishes `fail`, `absent` and
// `independent` are the ones apps/desktop/src/lab/Lab.svelte gained with this file; `offer`,
// `three`, `ad` were there. No stub: the Pod of the laboratory is the page's own, nothing asks
// the program.

const press = (selector, index = 0) =>
  `document.querySelectorAll(${JSON.stringify(selector)})[${index}]?.click()`;
/** The first guest's name in the row: the button that opens the guest's menu. */
const guest = press(".person--menu", 0);
/** The last item of the guest's menu: Remove from Pod. */
const remove = `[...document.querySelectorAll(".people__menu .people__item")].at(-1)?.click()`;
/** The way out of the Pod at the end of the row (End Pod, and in its question the same word). */
const end = press(".people__word", 0);
/** The Pod ends, by the host (the lab wish `recap=1` gives the page this). */
const over = "window.__end()";
/** Lets go of the focus the menu took, then the harness waits 1500 ms: the picture is of the menu at rest, not of a wash fading. */
const blur = "document.activeElement?.blur()";
/** The first of the four reactions: Love. */
const love = press(".reactions__one", 0);

/** The program's answers for friends: on, this side's id, and an empty list. */
const friends = `(command) =>
  command === "friends_state"
    ? { on: true, show_online: false, list_pod: false, share_stats: false, id: "orca-me", chosen: true }
    : command === "friends_list"
      ? { friends: [], incoming: [], outgoing: [] }
      : undefined`;

export const EXTRA = {
  // The people row with pictures (the lab wish `faces=1`: every seat's but the third): two people,
  // three people with the third on its initial, and a crowded row of six, which shows the
  // pictures alone. The names are those the native laboratory gives the same views.
  "playing&faces=1": { lab: "playing&faces=1" },
  "playing&three=1&faces=1": { lab: "playing&three=1&faces=1" },
  "playing&people=6&faces=1": { lab: "playing&people=6&faces=1" },
  "playing-guest&faces=1": { lab: "playing-guest&faces=1" },
  // The guest's menu: what guests may do, the offer of the Pod, taking the guest out.
  "guest-menu": { lab: "playing", steps: [guest, blur] },
  "guest-menu-remove": { lab: "playing", steps: [guest, remove, blur] },
  "guest-menu-offered": { lab: "playing&offer=1", steps: [guest, blur] },
  "guest-menu-update": { lab: "playing&offer=update", steps: [guest, blur] },
  // Add friend: the icon beside a name (a guest's view) and the item in the guest's menu (the
  // host's). The program is stubbed to say friends are on, with an id and nobody yet a friend.
  "guest-menu-friend": { lab: "playing&orcaid=1", steps: [guest, blur], stub: friends },
  "playing-guest&orcaid=1": { lab: "playing-guest&orcaid=1", stub: friends },
  // The offer of the Pod as the sides see it: the host waits, the guest is asked, the others
  // read whom it is between.
  "playing&offer=1": { lab: "playing&offer=1" },
  "playing-guest&offer=you": { lab: "playing-guest&offer=you" },
  "playing-guest&three=1&offer=2": { lab: "playing-guest&three=1&offer=2" },
  // Somebody's advertisement holds the Pod.
  "playing&ad=1": { lab: "playing&ad=1" },
  // End Pod with others in it asks first, by name and for all of them.
  "end-question": { lab: "playing", steps: [end] },
  "end-question-three": { lab: "playing&three=1", steps: [end] },
  // The one thing wrong on this side, under the stage's names, and its button.
  "playing&independent=1": { lab: "playing&independent=1" },
  "playing&fail=timeout": { lab: "playing&fail=timeout" },
  "playing&absent=1": { lab: "playing&absent=1" },
  "pod-empty&absent=1": { lab: "pod-empty&absent=1" },
  // A title of many words: two lines on the stage with an ellipsis at the end of the second,
  // one while something is wrong (`-webkit-line-clamp`). The wish is lab-only (Lab.svelte).
  "playing&longtitle=1": { lab: "playing&longtitle=1" },
  "playing&longtitle=1&fail=timeout": { lab: "playing&longtitle=1&fail=timeout" },
  // The compact player's other faces, in a window of 360 by 160 (run reference.mjs with
  // `--size 360x160`): somebody asks to join, the host offers this side the Pod, the Pod is
  // over (by the host's end, and a failed connection with the longest kind of reason). The
  // laboratory's `compact=1` wish takes any of its Pod states.
  "asking&compact=1": { lab: "asking&compact=1" },
  "playing-guest&offer=you&compact=1": { lab: "playing-guest&offer=you&compact=1" },
  "over-ended&compact=1": { lab: "over-ended&compact=1" },
  "over-unreachable&compact=1": { lab: "over-unreachable&compact=1" },
  // The card at the end of a Pod: after one reaction, and after none. 2.5.6's laboratory has
  // nothing behind End Pod, so its `recap=1` wish gives the page `__end()`, the view's end.
  recap: { lab: "playing&recap=1", steps: [love, over] },
  "recap-plain": { lab: "playing&recap=1", steps: [over] },
};
