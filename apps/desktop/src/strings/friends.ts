// <wtl> project: orca | file: apps/desktop/src/strings/friends.ts | author: watchthelight </wtl>
// Friends, online status, listed Pods and time together
// (docs/decisions/0014-friends-presence-and-listed-pods.md).
import { hoursOf } from "../lib/friends";

const providerNames: Record<string, string> = {
  spotify: "Spotify",
  tidal: "TIDAL",
  youtube_music: "YouTube Music",
  qobuz: "Qobuz",
  apple_music: "Apple Music",
  soundcloud: "SoundCloud",
  simulated: "Test player",
};

export const friends = {
  // Settings
  title: "Friends",
  settingsLine:
    "Friends use Orca's report service: it keeps your name, color and picture, your friends and whether you are online. What you play is sent only if you keep your time together there (below).",
  turnOn: "Use friends",
  showOnline: "Show friends when I'm online",
  listPod: "List my Pod under Join a Pod",
  listPodLine:
    "Anyone using Orca sees a listed Pod with your name, color, picture and service, and can ask to join. You decide about each person before they come in.",
  forget: "Forget my Orca id",
  forgetTitle: "Forget your Orca id?",
  forgetLine:
    "Your friends, requests and time together are deleted, here and on the report service. A new id is made if you turn friends on again.",
  forgetYes: "Forget",
  forgetNo: "Keep",
  forgotten: "Your Orca id and everything kept about it are deleted.",

  // The Friends screen
  open: "Friends",
  back: "Back",
  offLine: "Friends are off. Turn them on in Settings to add friends and see who is online.",
  toSettings: "Open Settings",
  yourCode: "Your friend code",
  codeLine: "Give it to someone you want as a friend. It works for a day.",
  newCode: "Make a code",
  /** The same button once a code stands there: the old one stops being shown. */
  anotherCode: "New code",
  copyCode: "Copy",
  codeCopied: "Copied",
  codeNotCopied: "Couldn't copy the code. Press Ctrl+C.",
  addTitle: "Add a friend",
  addField: "Friend code",
  // A friend request is sent, accepted, declined or cancelled. "Ask to join" below is another
  // thing: it asks a host for a place in a Pod.
  add: "Send request",
  requestSent: "Request sent. They see it the next time they open Friends.",
  // The service said the two are friends: they were already, or the other had asked first.
  nowFriends: "You're friends.",
  friendsWith: (name: string) => `You and ${name} are friends`,
  // "Cancel request" on a list that is older than their answer.
  acceptedMeanwhile: (name: string) => `${name} accepted your request. You're friends now.`,
  requestGone: "That request is no longer open.",
  listStale: "Couldn't refresh the list.",
  incoming: "Friend requests",
  outgoing: "Requests you sent",
  accept: "Accept",
  decline: "Decline",
  cancelRequest: "Cancel request",
  none: "No friends yet. Share your code, or add the people you share a Pod with.",
  online: "Online",
  offline: "Not online",
  hosting: (provider: string, people: number, seats: number) =>
    `Hosting a Pod on ${providerNames[provider] ?? provider}, ${people} of ${seats}`,
  join: "Ask to join",
  remove: "Remove",
  removeTitle: (name: string) => `Remove ${name} as a friend?`,
  removeLine: "Your time together is deleted for both of you. You can be friends again with a new code.",
  removeYes: "Remove",
  removeNo: "Keep",
  together: (listened: number, pods: number) =>
    `${hoursOf(listened)} listening together, ${pods} ${pods === 1 ? "Pod" : "Pods"}`,
  neverTogether: "No Pods together yet",
  // The Friends tab (2.1).
  settingsButton: "Friend settings",
  settingsTitle: "Friend settings",
  offInSettings: "Friends are off. Turn them on in Friend settings.",
  shareStats: "Keep our time together on Orca's service",
  shareStatsLine:
    "With this on, and only for friends who turned it on too, Orca's service keeps your time together, your Pods, the days you listened, and the titles and artists of songs you played together, so they follow you to another computer. Turning it off deletes them.",
  monthTitle: "This month",
  monthTime: (ms: number) => `${hoursOf(ms)} in Pods`,
  monthMost: (name: string, ms: number) => `Most with ${name === "" ? "a friend" : name}, ${hoursOf(ms)}`,
  monthNobody: "No Pods with friends yet this month",
  thisComputer: "On this computer",
  lastTogether: (day: string) => `Last Pod together ${day}`,
  streak: (days: number) => `${days} days in a row`,
  openFriend: (name: string) => `Open ${name}`,
  pageTitle: (name: string) => name,
  listened: "Listened together",
  podsShared: "Pods together",
  firstTime: "First time together",
  lovedBoth: "Songs you both loved",
  streakNow: "Days in a row",
  streakLongest: "Longest run",
  topTracks: "Top tracks together",
  topArtists: "Top artists together",
  needsBoth: "Top tracks and artists show when you both keep your time together on Orca's service.",
  noStats: "Nothing yet. Time together is counted while you share a Pod and something plays.",
  statsFailed: "Couldn't read your time together. Try again.",
  retry: "Try again",
  refresh: "Refresh",

  // Join a Pod
  hostedTitle: "Hosted Pods",
  hostedOff: "Turn on friends in Settings to see listed Pods.",
  hostedNone: "No Pods are listed right now.",
  hostedLine: "The host is asked before you come in.",
  friendTag: "Friend",
  seats: (people: number, seats: number) => `${people} of ${seats}`,
  service: (provider: string) => providerNames[provider] ?? provider,

  // In a Pod
  addFriend: "Add friend",
  friendAsked: (name: string) => `Friend request sent to ${name}`,

  failed: (reason: string) => {
    switch (reason) {
      case "off":
        return "Friends are off. Turn them on in Settings.";
      case "network":
        return "Couldn't reach the report service. Check your connection and try again.";
      case "not_found":
        return "Nobody has that code, or it's more than a day old.";
      case "own_code":
        return "That's your own code.";
      case "full":
        return "That Pod is full.";
      case "busy":
        return "Too many requests. Try again in a minute.";
      case "store":
        return "Couldn't save your Orca id on this computer.";
      default:
        return `That didn't work (${reason}).`;
    }
  },
};
