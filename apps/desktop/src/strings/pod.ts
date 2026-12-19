// <wtl> project: orca | file: apps/desktop/src/strings/pod.ts | author: watchthelight </wtl>
// Every word of the Pod screens: joining, inviting, the queue, playback, and the lines that say
// why something did not work. A line about a failure names the problem and, where there is
// one, what to do next.
import type {
  DialFailure,
  EndReason,
  FindFailure,
  InviteNotice,
  LoadFailure,
  OfferPast,
  PathKind,
  PresetName,
  Provider,
  Refusal,
  RefuseReason,
  RejectReason,
  RepeatMode,
  Role,
  StartFailure,
} from "../lib/pod";

const services: Record<Provider, string> = {
  spotify: "Spotify",
  tidal: "TIDAL",
  youtube_music: "YouTube Music",
  qobuz: "Qobuz",
  apple_music: "Apple Music",
  soundcloud: "SoundCloud",
  simulated: "Simulated player",
  none: "No player",
  other: "Another player",
};

const refused: Record<RefuseReason, string> = {
  full: "Pod is full",
  busy: "The host is answering someone else. Try again in a moment.",
  invitation: "Invalid code. Ask the host for a new code or link.",
  declined: "The host declined.",
  no_answer: "The host didn't answer.",
  version: "These versions of Orca can't connect. Update Orca on both computers.",
  closed: "The Pod isn't taking guests right now.",
  expired: "The code has expired. Ask the host for a new one.",
  other: "The host refused the connection.",
};

const unreachable: Record<DialFailure, string> = {
  unreachable: "Couldn't reach the host. Make sure the Pod is still open and try again.",
  no_shared_relay: "Couldn't reach the Pod's relay. Try hosting the Pod or switching networks.",
  timeout: "The host didn't answer in time.",
  code_rejected: "Invalid code. No Pod has this code.",
  refused: "The host refused the connection.",
  local: "This computer couldn't open a connection.",
};

const ended: Record<EndReason, string> = {
  host_ended: "The host ended the Pod.",
  host_quit: "The host closed Orca, so the Pod has ended.",
  removed: "The host removed you from the Pod.",
  other: "The Pod has ended.",
};

const rejected: Record<RejectReason, string> = {
  not_allowed: "The host didn't allow that.",
  gone: "That track is no longer in the queue.",
  anchor_gone: "The queue changed before the move arrived.",
  full: "The queue is full.",
  stale: "The queue changed before this arrived.",
  invalid: "The host didn't accept the change.",
  too_fast: "Too many changes at once. Try again in a moment.",
  other: "The host didn't accept the change.",
};

const inviteNotices: Record<InviteNotice, string> = {
  code_expired: "The code has expired.",
  code_burned: "The code was entered wrong too many times and no longer works.",
  revoked: "The invitations were cancelled.",
  link_expired: "The link has expired.",
  busy: "Someone is already joining.",
  failed: "Couldn't make a new invitation.",
};

const loadFailures: Record<LoadFailure, string> = {
  unavailable: "Track unavailable",
  player: "The player didn't load the track.",
  timeout: "The player didn't answer in time. If Resync doesn't help, restart the player.",
  mismatch: "The player loaded a different track.",
  independent: "Playing independently",
  other: "The player doesn't have this track.",
};

const paths: Record<PathKind, string> = {
  direct: "Direct",
  local: "Local network",
  relayed: "Relay",
  unavailable: "No path",
};

const pathsShort: Record<PathKind, string> = {
  direct: "P2P",
  local: "LAN",
  relayed: "Relay",
  unavailable: "No path",
};

const presets: Record<PresetName, string> = {
  balanced: "Balanced",
  precision: "Precision",
  smooth: "Smooth",
  custom: "Custom",
};

const repeats: Record<RepeatMode, string> = {
  off: "Repeat off",
  queue: "Repeat queue",
  track: "Repeat track",
};

/** A whole number of milliseconds with its sign, as the instrument strip shows it. */
function signed(ms: number): string {
  const whole = Math.round(ms);
  return `${whole < 0 ? "\u2212" : "+"}${Math.abs(whole)}ms`;
}

export const pod = {
  services,
  host: "Host",
  /** The line under a name: the service, and the word Host for the host. */
  roleLine: (service: string, role: Role): string =>
    role === "host" ? `${service} \u00b7 Host` : service,

  // The name the other side sees.
  nameTitle: "Your name",
  nameField: "Name",
  nameHint: "The people in your Pod see this name.",
  nameContinue: "Continue",
  nameTooLong: "The name can be up to 40 characters.",

  // Joining.
  joinTitle: "Join a Pod",
  joinField: "Pod code or link",
  join: "Join",
  back: "Back",
  invalidCode: "Invalid code",
  connecting: "Connecting\u2026",
  waitingForHost: "Waiting for host",
  sameNumberAtHost: "The host sees the same number.",
  cancel: "Cancel",

  // Inviting.
  invite: "Invite",
  queue: "Queue",
  podCode: "Pod code",
  copyLink: "Copy link",
  copyCode: "Copy code",
  copied: "Copied",
  notCopied: (reason: string): string => `Not copied (${reason}).`,
  newCode: "New code",
  newLink: "New link",
  emptySeat: "Your friend",
  waitingForFriend: "Waiting for someone to join",
  /** The empty seat once one guest is in: a Pod takes eight people. */
  inviteAnother: "Invite someone",
  inviteFirst: "Invite someone",
  /** Names as a sentence says them. */
  together: (names: string[]): string =>
    names.length < 2 ? (names[0] ?? "") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`,
  podIsFull: "Pod is full",
  wantsToJoin: (name: string): string => `${name} wants to join`,
  sameNumberAtFriend: "Your friend sees the same number.",
  admit: "Let in",
  decline: "Decline",
  askFirst: "Ask before letting anyone in",
  askFirstTip: "On: you decide before a friend with the link comes in. Joining with the code always asks you.",
  inviteNotices,

  // In the Pod.
  endPod: "End Pod",
  leavePod: "Leave Pod",
  endQuestion: (name: string): string => `End the Pod for ${name} too?`,
  /** The same question when the names do not fit. */
  endQuestionAll: "End the Pod for everyone?",
  /** The menu a host opens on a guest. Its permissions hold for every guest, so it is not
   *  named as what this one guest can do. */
  guestMenu: "Guest options",
  /** The same for a screen reader, which also needs to hear whose button it is. */
  guestMenuOf: (name: string): string => `${name}, guest options`,
  inSync: "In sync",
  reconnecting: "Reconnecting\u2026",
  /** The people whose connection dropped, by name. */
  isReconnecting: (names: string): string => `${names} reconnecting\u2026`,
  /** The people who are gone, by name. */
  isDisconnected: (names: string): string => `${names} disconnected`,
  disconnected: "Disconnected",
  /** Under a name: that person's player plays an advertisement, which the Pod waits for. */
  inAd: "Playing an ad",
  /** Beside End Pod while somebody's advertisement holds the Pod. */
  adWait: (names: readonly string[], yours: boolean): string => {
    if (yours && names.length === 0) return "Waiting for your ad to finish.";
    if (!yours && names.length === 1) return `Waiting for an ad to finish for ${names[0]}.`;
    return "Waiting for ads to finish.";
  },
  syncing: "Syncing\u2026",
  resync: "Resync",
  // Each says whom it is about: the menu is opened on one guest, and these hold for all.
  mayQueue: "Guests can change the queue",
  mayPlay: "Guests can control playback",
  removeGuest: "Remove from Pod",
  /** The removal item in one guest's menu: it is about that person only. */
  removeNamed: (name: string): string => `Remove ${name} from Pod`,
  /** Over the permissions in a guest's menu: they hold for every guest. */
  allGuests: "All guests",
  /** The same menu item once chosen: choosing it again removes the friend. */
  removeGuestSure: (name: string): string => `Yes, remove ${name}`,

  // Handing the Pod to a guest (2.5.5). The guest's Orca starts hosting only on Accept.
  transferHost: "Transfer host",
  transferHostTo: (name: string): string => `Transfer host to ${name}`,
  transferTakeBack: "Take back the offer",
  /** Why the item is off: somebody would be left behind, or this build cannot do it. */
  transferNeedsUpdate: "Everyone in the Pod needs Orca 2.5.5 or later.",
  transferUnsupported: "This build can't hand a Pod over.",
  /** The request the guest gets, with the host's name. */
  offerToYou: (host: string): string => `${host} offered to transfer host to you`,
  offerAccept: "Accept",
  offerDecline: "Decline",
  /** Under Accept on pointing: what a yes does on this computer. */
  offerAcceptHint: "Your Orca hosts the Pod from then on. Nothing starts before you accept.",
  offerStarting: "Starting to host\u2026",
  offerCantHost: "This build can't host a Pod.",
  /** At the host while the guest has not answered. Short: it shares the row with the people. */
  offerWaiting: (name: string): string => `Asked ${name} to host`,
  offerTakeBack: "Take back",
  /** For everybody else in the Pod. */
  offerToOther: (host: string, name: string): string => `${host} offered to transfer host to ${name}.`,
  /** How it came out. `yours`: the Pod was offered to this side. `hosting`: this side hosts. */
  offerPast: (past: OfferPast, hosting: boolean): string | null => {
    const still = hosting ? " You're still the host." : "";
    switch (past.outcome) {
      case "moved":
        return past.yours ? "You're the host now." : `${past.name} is the host now.`;
      case "declined":
        return past.yours ? null : `${past.name} declined.${still}`;
      case "no_answer":
        return past.yours ? "The offer ran out." : `${past.name} didn't answer.${still}`;
      case "left":
        return past.yours ? null : `${past.name} left.${still}`;
      case "failed":
        return past.yours ? "Couldn't start hosting." : `${past.name} couldn't start hosting.${still}`;
      case "withdrawn":
        return past.yours ? "The offer was taken back." : null;
    }
  },
  simulated: "Simulated player. No sound is played.",

  // Playback.
  play: "Play",
  pause: "Pause",
  next: "Next",
  previous: "Previous",
  shuffle: "Shuffle",
  repeat: "Repeat",
  repeats,
  volume: "Volume",
  position: "Position",
  volumeValue: (percent: number): string => `${Math.round(percent)} percent`,
  noVolume: "Can't read the player's volume.",
  // Mutes the player on this computer only. The Pod keeps playing, so unmuting is in time.
  mute: "Mute",
  muteHint: "Mute on this computer only. The Pod keeps playing for everyone.",
  unmuteHint: "Unmute. You hear the Pod where it is now.",
  playbackLocked: "The host has locked playback.",
  nothingPlaying: "Nothing is playing",
  playerAbsent: (service: string): string => `${service} isn't running.`,
  openPlayer: (service: string): string => `Open ${service}`,

  // Queue.
  upNext: "Up next",
  addTracks: "Add tracks",
  add: "Add",
  playNext: "Play next",
  playNow: "Play now",
  moveToTop: "Move to top",
  remove: "Remove",
  // The same two buttons as a screen reader hears them: a queue has one of each in every row.
  moveToTopOf: (title: string): string => `Move ${title} to top`,
  removeOf: (title: string): string => `Remove ${title}`,
  clearQueue: "Clear queue",
  clearQuestion: "Clear queue?",
  queueEmpty: "Queue is empty",
  queueLocked: "The host has locked the queue.",
  bothLocked: "The host has locked the queue and playback.",
  showQueue: "Show queue",
  hideQueue: "Hide queue",
  /** What comes after the track that plays. */
  summary: (tracks: number, minutes: number): string =>
    `Up next: ${tracks} ${tracks === 1 ? "track" : "tracks"}, ${minutes} min`,
  addedBy: (name: string): string => `Added by ${name}`,
  reorderHint: "Drag to reorder",
  moved: (title: string, place: number): string => `${title} moved to position ${place}`,
  moveCancelled: "Move cancelled",
  /** Two neighbours changed places. Which of them was carried is not known, so neither is. */
  swapped: (first: string, second: string): string => `${first} and ${second} changed places`,
  addedByOther: (name: string, title: string): string => `${name} added ${title}`,
  addedManyByOther: (name: string, count: number): string => `${name} added ${count} tracks`,
  removedFromQueue: (title: string): string => `${title} was removed`,
  removedMany: (count: number): string => `${count} tracks were removed`,
  /** The order changed and the list does not say how: a shuffle, or several moves at once. */
  reordered: "The queue order changed",
  /** This side cleared the queue and the host's queue is empty. */
  cleared: "Queue cleared",
  rowKeys: "Enter plays the track now. Alt with the arrow keys moves it. Delete removes it.",

  // Adding tracks.
  searchField: "Search or paste a track link",
  searching: "Searching\u2026",
  noResults: "No tracks found",
  searchOn: (service: string): string => `Search uses the ${service} catalog.`,
  noCatalog:
    "Can't search in this Pod. Before the next one, restart your music player from the home screen, or sign in to your music service in Settings.",
  searchFailed: (reason: string): string => `Search failed (${reason}).`,
  added: "Added",
  adding: "Adding\u2026",
  // Who can play a result before it is queued (2.5). `you` stands in the list as "you".
  has: {
    you: "you",
    available: (names: string): string => `Available for ${names}.`,
    other: (names: string): string => `Another version for ${names}.`,
    unavailable: (names: string): string => `Unavailable for ${names}.`,
    unknown: (names: string): string => `Not known yet for ${names}.`,
  },
  close: "Close",

  // A track this side cannot play.
  trackUnavailable: "Track unavailable",
  unavailableOn: (service: string): string => `Track unavailable on ${service}`,
  unavailableFor: (name: string): string => `Track unavailable for ${name}`,
  linkNeedsCatalog:
    "Can't read that link in this Pod. Before the next one, restart your music player from the home screen, or sign in to your music service in Settings.",
  looking: "Looking up\u2026",
  otherRecording: (title: string): string => `Another recording was found: ${title}`,
  useIt: "Use it",
  linkField: (service: string): string => `${service} track link`,
  useLink: "Use link",
  pasteLink: "Paste link",
  byHand: "Chosen by hand",
  preview: (service: string): string =>
    `Only a preview of this track plays in ${service}. Sign in to ${service} for the whole track.`,
  loadFailures,

  // Sync.
  sync: "Sync",
  transport: "Transport",
  latency: "Latency",
  jitter: "Jitter",
  offset: "Offset",
  drift: "Drift",
  driftOf: (name: string): string => `Drift, ${name}`,
  playLatency: "Player latency",
  corrections: "Corrections",
  lastCorrection: "Last correction",
  never: "None",
  secondsAgo: (seconds: number): string => `${seconds} s ago`,
  preset: "Preset",
  presets,
  threshold: "Correction threshold",
  interval: "Correction interval",
  manualOffset: "Manual offset",
  follow: "Follow the Pod",
  restoreDefaults: "Restore defaults",
  resetClock: "Reset clock",
  exportDiagnostics: "Export diagnostics",
  exported: "Copied to the clipboard",
  notMeasured: "Not measured",
  relayIgnored:
    "The invitation named a relay server that Orca doesn't use. The connection was made without it.",
  paths,
  tradeOff: "Tighter sync means more corrections. Each correction is a short break in the sound.",
  reported:
    "Positions are the ones the players report. The sound at the speakers isn't measured.",
  tips: {
    transport: "How the two computers are connected.",
    latency: "Round trip time of a message to the other side.",
    jitter: "How much the round trip time varies.",
    offset: "Difference between this computer's clock and the host's, measured over the connection.",
    drift: "Your player's reported position minus the Pod's position.",
    playLatency: "The time your player takes from the play command to playing, as measured.",
    threshold: "A drift above this is corrected with a seek.",
    interval: "The least time between two corrections.",
    manualOffset:
      "Shifts your player against the Pod. Positive plays later. For when the two sides sound apart although the drift is small.",
    follow: "Off: Orca stops steering your player until this is turned on again.",
  },
  ms: (value: number): string => `${Math.round(value)} ms`,
  /** A difference with its sign, as the Sync panel lists it. */
  signedMs: (value: number): string => {
    const whole = Math.round(value);
    return `${whole < 0 ? "\u2212" : "+"}${Math.abs(whole)} ms`;
  },
  seconds: (ms: number): string => `${(ms / 1000).toFixed(1)} s`,
  plusMinus: (value: number, spread: number): string =>
    `${signed(value).replace("ms", "")} \u00b1 ${Math.round(spread)} ms`,

  // The instrument strip.
  strip: {
    path: pathsShort,
    signed,
    rtt: (ms: number): string => `RTT ${Math.round(ms)}ms`,
    offset: (ms: number): string => `Offset ${signed(ms)}`,
    drift: (ms: number): string => `Drift ${signed(ms)}`,
    stale: "Last measured too long ago to trust.",
    open: "Open the sync panel",
  },

  // The compact player.
  compactPlayer: "Compact player",
  fullWindow: "Full window",
  alwaysOnTop: "Always on top",
  noCompact: (reason: string): string => `Couldn't open the compact player (${reason}).`,
  noFullWindow: (reason: string): string =>
    `Couldn't restore the full window (${reason}).`,
  noOnTop: (reason: string): string => `Couldn't change Always on top (${reason}).`,

  // Quitting from the tray icon.
  quitTitle: (role: Role): string => (role === "host" ? "End Pod and quit?" : "Leave Pod and quit?"),
  quitHost: (name: string | null): string =>
    name === null ? "Quitting ends the Pod." : `Quitting ends the Pod for ${name} too.`,
  quitGuest: "Quitting leaves the Pod.",
  quitConfirm: (role: Role): string => (role === "host" ? "End Pod and quit" : "Leave Pod and quit"),

  // Closing the window during a Pod. Said once, the first time.
  closeTitle: "Close the window?",
  closeLine: "The Pod goes on. Orca stays in the tray, and its icon opens the window again.",
  closeConfirm: "Close window",

  // Leaving or ending the Pod for something that was chosen outside the Pod screen: an
  // invitation link that was opened outside Orca, or End Pod on the tray icon.
  leaveTitle: (role: Role): string => (role === "host" ? "End Pod?" : "Leave Pod?"),
  leaveConfirm: (role: Role): string => (role === "host" ? "End Pod" : "Leave Pod"),
  trayHost: (name: string | null): string =>
    name === null ? "This ends the Pod." : `This ends the Pod for ${name} too.`,
  linkHost: (name: string | null): string =>
    name === null
      ? "An invitation link was opened. To join that Pod, end this one first."
      : `An invitation link was opened. To join that Pod, end this one first. That ends it for ${name} too.`,
  linkGuest: "An invitation link was opened. To join that Pod, leave this one first.",

  // Why a Pod is over.
  home: "Home",
  over: {
    left: "You left the Pod.",
    endedByYou: "You ended the Pod.",
    host_lost: "The connection to the host was lost and didn't come back.",
    unanswered: "The host didn't answer.",
    violation: "The connection was closed because of a protocol error.",
    ended,
    refused,
    unreachable,
  },

  startFailure: (failure: StartFailure, player: string): string => {
    switch (failure.kind) {
      case "busy":
        return "This window is already in a Pod.";
      case "invitation":
        return "Invalid code";
      case "link_gone":
        return "This link was used already or is more than a day old. Ask the host for a new one.";
      case "name":
        return "The name must have 1 to 40 characters.";
      case "player":
        return `Orca can't see ${player}. Open ${player} and try again (${failure.detail}).`;
      case "network":
        return `Couldn't open a connection (${failure.detail}).`;
    }
  },

  refusal: (refusal: Refusal): string => {
    switch (refusal.kind) {
      case "rejected":
        return rejected[refusal.reason] ?? rejected.other;
      case "host_only":
        return "Only the host can do this.";
      case "guest_only":
        return "Only the guest can do this.";
      case "over":
        return "The Pod has ended.";
      case "invalid":
        return `The request wasn't valid (${refusal.what}).`;
      case "no_item":
        return "That track is no longer in the queue.";
      case "wrong_service":
        return "That link is from another music service.";
      case "no_alternative":
        return "No other recording was found.";
      case "nobody_asking":
        return "Nobody is waiting to join.";
      case "invitation":
        return `Couldn't make an invitation (${refusal.what}).`;
      case "nothing_current":
        return "Nothing is playing.";
      case "no_such_track":
        return "The service has no track for that link.";
      case "busy":
        return "The last request is still running.";
      case "player":
        return `The player didn't respond (${refusal.what}).`;
      case "no_offer":
        return "The offer is over.";
      case "hosting":
        return `Couldn't start hosting (${refusal.what}).`;
    }
  },

  /** `service` is the catalog that was asked, by name, where the screen knows it. */
  findFailure: (failure: FindFailure, service: string | null = null): string => {
    switch (failure.kind) {
      case "no_pod":
        return "The Pod has ended.";
      case "no_catalog":
        return "Can't search in this Pod. Before the next one, restart your music player from the home screen, or sign in to your music service in Settings.";
      case "not_a_link":
        return "That isn't a Spotify, TIDAL, YouTube Music, Qobuz, Apple Music or SoundCloud track link.";
      case "no_such_track":
        return "The service has no track for that link.";
      case "refused":
        // Only TIDAL has a sign-in in Orca, so only there is signing in again a way out.
        if (service === services.tidal) {
          return "TIDAL refused the request. Sign out of TIDAL in Settings and sign in again.";
        }
        return service === null
          ? "The music service refused the request."
          : `${service} refused the request.`;
      case "failed":
        return `The catalog didn't answer (${failure.detail}).`;
    }
  },

  /** For a failure the shell sent in a shape this build does not know. */
  unknownFailure: (detail: string): string =>
    `Orca got an answer it doesn't understand (${detail}). Try again, or restart Orca.`,

  /** Web Control: a phone on the same network drives the Pod (docs/decisions/0016). */
  webControl: {
    title: "Control from a phone",
    // Said once there is a code to scan, not before.
    localStart: "Same Wi-Fi",
    anyStart: "Any network",
    // What each choice costs stands under it, before it is made.
    localHint:
      "The phone must be on the same Wi-Fi as this computer. Nothing leaves your network. If Windows asks about the network, allow it.",
    anyHint:
      "Works on any network. While it's on, commands and searches go through Orca's relay. Audio doesn't.",
    starting: "Starting\u2026",
    stop: "Stop",
    // The address under the code, to a screen reader. On screen it stands alone.
    address: "Address for the phone's browser",
    failed: (why: string): string =>
      `Web Control didn't start (${why}). Try again, or use the other option.`,
  },
  // Reactions to the track that plays (Orca 2.1).
  reactions: {
    group: "Reactions",
    names: { love: "Love", fire: "Fire", laugh: "Funny", wow: "Wow" },
    // The button's name to a screen reader, with how many gave it.
    button: (name: string, count: number, mine: boolean): string =>
      `${name}${count > 0 ? `, ${count}` : ""}${mine ? ", yours" : ""}`,
    off: "Reactions need Orca 2.1 on the host's computer.",
  },
  // A note on a track someone adds, shown to everyone when it starts.
  note: {
    label: "Note for everyone",
    placeholder: "Optional. Shown when the song starts.",
    hint: "Goes with the next song you add.",
    off: "Notes need Orca 2.1 on the host's computer.",
    from: (name: string): string => (name === "" ? "Note" : `From ${name}`),
    inQueue: (note: string): string => `Note: ${note}`,
  },
  // The Pod's chat (2.1): only while in a Pod, and gone when it ends.
  chat: {
    title: "Pod chat",
    open: "Pod chat",
    openWith: (n: number): string => (n === 1 ? "Pod chat, 1 new message" : `Pod chat, ${n} new messages`),
    close: "Back to the queue",
    field: "Message everyone in the Pod",
    send: "Send",
    empty: "Say something to everyone here. Nobody keeps the chat after the Pod ends.",
    off: "Chat needs Orca 2.1.2 or later on the host's computer.",
    you: "You",
    someone: "Someone who left",
    failed: "Couldn't send. Try again.",
  },
  // The card at the end of a Pod.
  recap: {
    title: "This Pod",
    played: (n: number): string => (n === 1 ? "1 song played" : `${n} songs played`),
    top: "Top tracks",
    most: "Most reactions",
    added: "Who added what",
    count: (n: number): string => (n === 1 ? "1 song" : `${n} songs`),
    someone: "Someone",
  },
} as const;
