<!-- <wtl> project: orca | file: apps/desktop/src/lab/Lab.svelte | author: watchthelight </wtl> -->
<!-- The design laboratory: one screen in one state, so that its look can be judged on the real
     window without two people and two players. The Pod states are views a real engine made
     (fixtures/pod/). Everything else is made up, nothing here is measured, and nothing here is
     in a built page.

     The address picks the state: ?lab=playing. A Pod state takes two more wishes:
     art=muted|dark|bright|saturated|mono|warm|none for the cover of what plays, queue=N for
     how many tracks come next, and compact=1 for the compact player, in a window that was
     started at its size (ORCA_DEV_SIZE=360x160). quit=1 puts the question about quitting over
     the screen, close=1 the one about closing the window. ad=1 (or ad=0,1) has those seats
     play an advertisement, as YouTube Music without Premium does. -->
<script lang="ts">
  import { emit } from "@tauri-apps/api/event";
  import { onMount, untrack } from "svelte";
  import Frame from "../chrome/Frame.svelte";
  import type { ArtSource } from "../lib/art";
  import { CompactPlayer } from "../lib/compact.svelte";
  import type { FriendsDesk } from "../lib/friends";
  import { applySky, skyAt } from "../lib/sky";
  import { startLiveSky, stopLiveSky } from "../lib/livesky";
  import type { Player, PlayerStatus } from "../lib/players";
  import { PANES, type Pane } from "../lib/settings";
  import { friend, SEATS, type Item, type LoadFailure, type ParticipantId } from "../lib/pod";
  import * as shell from "../lib/shell";
  import { Surroundings } from "../lib/surroundings.svelte";
  import Backdrop from "../pod/Backdrop.svelte";
  import Faces from "../pod/Faces.svelte";
  import Friends from "../screens/Friends.svelte";
  import Home from "../screens/Home.svelte";
  import Intro from "../screens/Intro.svelte";
  import Surface from "../ui/Surface.svelte";
  import { screen as screenMoves } from "../lib/enter";
  import madeBy from "../assets/made-by.webp?inline";
  import CrashReport from "../ui/CrashReport.svelte";
  import SendLogs from "../ui/SendLogs.svelte";
  import Join from "../screens/Join.svelte";
  import Name from "../screens/Name.svelte";
  import Pod from "../screens/Pod.svelte";
  import Settings from "../screens/Settings.svelte";
  import { settings as settingsWords } from "../strings/settings";
  import { players as playerWords } from "../strings/players";
  import { pod as words } from "../strings/pod";
  import Question from "../ui/Question.svelte";
  import { labArt } from "./art";
  import { build, connected } from "./fixtures";
  import { isPodState, LabPod } from "./pod.svelte";
  import Support from "./Support.svelte";
  import Type from "./Type.svelte";

  let { state: name }: { state: string } = $props();

  const wishes = new URLSearchParams(location.search);
  // `sky=<deg>`: preview the live sky at a sun elevation in degrees (0 horizon, -6 civil dusk,
  // -18 night). For looking at the colours across a day without a place set.
  const skyWish = wishes.get("sky");
  onMount(() => {
    if (skyWish !== null) {
      const elevation = Number.parseFloat(skyWish);
      applySky(elevation);
      // The foreground that goes with that sky, as the live sky puts it on (lib/livesky.ts).
      const ink = skyAt(elevation).ink;
      document.documentElement.dataset.sky = ink === "pale" ? "night" : ink === "blue" ? "blue" : "day";
      return;
    }
    // Without the wish the sky is the program's own, so the dial in the title bar turns the
    // same sky here as there (chrome/Sundial.svelte).
    startLiveSky();
    return stopLiveSky;
  });
  const count = Number.parseInt(wishes.get("queue") ?? "", 10);
  // `lag=<ms>`: the Pod answers that much later, as a guest waits for its host.
  // `refuse=move,add`: the Pod refuses those commands, and `refuse=move:2` only the second
  // move. `ahead=1`: this side's changes to the queue show before the answer and are counted
  // as unanswered, as the engine of a guest draws them, with `answer=first` when the answer
  // is to reach the page before the view that follows from it. A script reaches the Pod as
  // `window.__lab` to act as another listener.
  const lag = Number.parseInt(wishes.get("lag") ?? "", 10);
  // `flow=<ms>`, with `lab=home` or `lab=join`: the screen is real and its button makes a Pod
  // that answers after that many milliseconds (0: at once), so the way from Home or Join into
  // the Pod can be watched and timed. `flow=fail` (after `after=<ms>`, 400 unless given): no
  // Pod, a reason. `flow=never`: it never answers, until Cancel. `window.__flow` lets a script
  // press, cancel, and leave the Pod again.
  const flow = wishes.get("flow");
  const podName = untrack(() => (flow === null ? name : name === "join" ? "playing-guest" : "pod-empty"));
  const made = untrack(() =>
    isPodState(podName)
      ? new LabPod(podName, {
          art: wishes.get("art"),
          queue: Number.isNaN(count) ? null : count,
          lag: Number.isNaN(lag) ? null : lag,
          refuse: (wishes.get("refuse") ?? "").split(",").filter((word) => word !== ""),
          ahead: wishes.get("ahead") !== null,
          answer: wishes.get("answer") === "first" ? "first" : "last",
          adverts: (wishes.get("ad") ?? "")
            .split(",")
            .map((seat) => Number.parseInt(seat, 10))
            .filter((seat) => !Number.isNaN(seat)),
        })
      : null,
  );
  /** With `flow`, the Pod is not there until the flow has brought it. */
  let arrived = $state(flow === null);
  const pod = $derived(arrived ? made : null);
  if (made !== null) (window as unknown as { __lab?: LabPod }).__lab = made;
  let flowing = $state(false);
  let flowFailed = $state(false);
  let flowTimer: ReturnType<typeof setTimeout> | undefined;
  function flowBegin(): void {
    if (flowing) return;
    flowing = true;
    flowFailed = false;
    if (flow === "never") return;
    const after = flow === "fail" ? Number.parseInt(wishes.get("after") ?? "400", 10) : Number.parseInt(flow ?? "0", 10);
    flowTimer = setTimeout(() => {
      flowing = false;
      if (flow === "fail") flowFailed = true;
      else arrived = true;
    }, after);
  }
  function flowCancel(): void {
    clearTimeout(flowTimer);
    flowing = false;
  }
  function flowLeave(): void {
    arrived = false;
  }
  if (flow !== null) {
    (window as unknown as { __flow?: object }).__flow = { begin: flowBegin, cancel: flowCancel, leave: flowLeave };
  }
  // A track nobody has a cover of: the stage keeps its quiet tile and the window stays as it is.
  // `lateart=1`: like the shell, a row has a cover only once it has an address, and the addresses
  // come two seconds after the Pod opens, as when this side's lookup is still running.
  const late = wishes.get("lateart") !== null;
  // `reach=spotify` or `reach=tidal`: this side's service is that one, so Add tracks reaches the
  // listener's real library (the Spotify app, or the TIDAL sign-in) through the real commands.
  const reachWish = wishes.get("reach");
  const ownReach =
    reachWish === "spotify" || reachWish === "tidal"
      ? ({ provider: reachWish, search: reachWish, lookup: true } as const)
      : null;
  const art: ArtSource =
    wishes.get("art") === "none"
      ? { ...labArt, current: () => Promise.resolve(null) }
      : late
        ? { ...labArt, thumb: (track, address) => (address === null ? Promise.resolve(null) : labArt.thumb(track, address)) }
        : labArt;
  // The Friends screen with made-up people. `stale=1`: a request goes through and the list
  // cannot be read again after it. `nocode=1`: no friend code is made. `already=1`: the
  // service answers a request with "you are friends". `accepted=1`: the list on show is old,
  // and Sam, whose request is shown as open, has accepted it in the meantime.
  // `changes=1`: from the second reading on, the friend with the long name is online.
  const sample = (id: string, name: string, hue: number) => ({ id, name, hue, has_picture: false });
  let asked = $state(false);
  let listed = 0;
  let removed = $state(0);
  (window as unknown as { __friends?: () => number }).__friends = () => removed;
  // `slow=<ms>`: every answer of the made-up friends desk comes that much later, as from a
  // service far away.
  const slowMs = Number(wishes.get("slow") ?? "0") || 0;
  const delayed = <T,>(value: Promise<T>): Promise<T> =>
    slowMs <= 0 ? value : new Promise((done) => setTimeout(() => done(value), slowMs));
  const friendsDesk: FriendsDesk = lateDesk({
    // Time together as the service keeps it for Kai, and nothing kept for the other friend.
    stats: (id) =>
      Promise.resolve({
        shared:
          id === "f1"
            ? {
                shared: true,
                listened_ms: 12_000_000,
                pods: 7,
                first_ms: Date.UTC(2026, 9, 3),
                last_ms: Date.UTC(2026, 11, 14),
                tracks: [
                  { title: "Blue hour", artist: "Lune", ms: 1_800_000 },
                  { title: "Weightless", artist: "Marconi Union", ms: 1_200_000 },
                ],
                artists: [{ artist: "Lune", ms: 2_400_000 }],
                loved: 9,
                streak: 4,
                longest: 11,
              }
            : null,
        local: id === "f1" ? { listened_ms: 11_000_000, pods: 6, tracks: 100, first_ms: 0, last_ms: 0 } : null,
        local_streak: 0,
        local_longest: 0,
        local_loved: 0,
      }),
    summary: () =>
      Promise.resolve({ month: "2026-12", pod_ms: 9_000_000, most: { id: "f1", name: "Kai", ms: 5_400_000 }, local: false }),
    state: () => Promise.resolve({ on: true, show_online: true, list_pod: false, share_stats: true, id: "lab", chosen: true }),
    list: () =>
      asked && wishes.get("stale") !== null
        ? Promise.reject(new Error("network"))
        : (listed += 1) > 1 && wishes.get("accepted") !== null
          ? Promise.resolve({
              friends: [{ ...sample("o1", "Sam", 300), since_ms: 0, online: false, hosting: null, together: null }],
              incoming: [],
              outgoing: [],
            })
          : Promise.resolve({
            friends: [
              {
                ...sample("f1", "Kai", 200),
                since_ms: 0,
                online: true,
                hosting: { provider: "spotify", people: 2, seats: 8 },
                together: { listened_ms: 12_000_000, pods: 7, tracks: 120, first_ms: 0, last_ms: 0 },
                last_together_ms: Date.UTC(2026, 11, 14),
                streak: 4,
                shares_stats: true,
              },
              {
                ...sample("f2", "A friend with a very long name that does not fit", 30),
                since_ms: 0,
                online: listed > 1 && wishes.get("changes") !== null,
                hosting: null,
                together: null,
              },
            ],
            incoming: [sample("i1", "Noor", 120)],
            outgoing: asked ? [sample("o1", "Sam", 300), sample("o2", "Rin", 60)] : [sample("o1", "Sam", 300)],
          }),
    code: () =>
      wishes.get("nocode") !== null
        ? Promise.reject(new Error("network"))
        : Promise.resolve({ code: "KVXPQMRT", expires_ms: Date.now() + 86_400_000 }),
    ask: () => {
      asked = true;
      return Promise.resolve(wishes.get("already") !== null ? "friends" : "sent");
    },
    answer: () => Promise.resolve(),
    remove: () => {
      removed += 1;
      return Promise.resolve();
    },
  });
  /** The same desk with every answer made late (`slow=`). */
  function lateDesk(desk: FriendsDesk): FriendsDesk {
    const { stats, summary } = desk;
    return {
      ...desk,
      state: () => delayed(desk.state()),
      list: () => delayed(desk.list()),
      code: () => delayed(desk.code()),
      ...(stats === undefined ? {} : { stats: (id: string) => delayed(stats(id)) }),
      ...(summary === undefined ? {} : { summary: () => delayed(summary()) }),
    };
  }
  // Settings with made-up friends: one request and twelve friends, Kai first and hosting a Pod
  // with room. `friends=empty`: nobody yet. `friends=fail`: the first read of the list fails and
  // Retry works. `friends=down`: every read fails. `role=host` or `role=guest`: Settings opened
  // in a Pod. `namefail=1`: the Pod refuses a new name. `pane=<category>`: the category shown.
  const friendsWish = wishes.get("friends");
  const twelve = ["Kai", "A friend with a very long name that does not fit", "Ren", "Ash", "Kit", "Lee", "Max", "Ivy", "Jun", "Ola", "Pia", "Teo"];
  let settingsReads = 0;
  const settingsFriendsDesk: FriendsDesk = {
    ...friendsDesk,
    list: () => {
      settingsReads += 1;
      if (friendsWish === "down" || (friendsWish === "fail" && settingsReads === 1)) {
        return Promise.reject(new Error("network"));
      }
      if (friendsWish === "empty") return Promise.resolve({ friends: [], incoming: [], outgoing: [] });
      return Promise.resolve({
        friends: twelve.map((who, at) => ({
          ...sample(`f${at + 1}`, who, (200 + 29 * at) % 360),
          since_ms: 0,
          online: at % 3 === 0,
          hosting: at === 0 ? { provider: "spotify", people: 2, seats: 8 } : null,
          together: at < 6 ? { listened_ms: 12_000_000 - at * 1_500_000, pods: 7 - at, tracks: 120, first_ms: 0, last_ms: 0 } : null,
          last_together_ms: at < 6 ? Date.UTC(2026, 11, 14 - at) : null,
          streak: at === 0 ? 4 : 0,
          shares_stats: at < 3,
        })),
        incoming: [sample("i1", "Noor", 120)],
        outgoing: [],
      });
    },
  };
  let labFriendsState = $state({ on: true, show_online: true, list_pod: false, share_stats: true, id: "lab" as string | null, chosen: true });
  const friendSettingsDesk = {
    state: () => Promise.resolve({ ...labFriendsState }),
    set: (choice: { on: boolean; showOnline: boolean; listPod: boolean; shareStats?: boolean }) => {
      labFriendsState = {
        ...labFriendsState,
        on: choice.on,
        show_online: choice.showOnline,
        list_pod: choice.listPod,
        share_stats: choice.shareStats ?? labFriendsState.share_stats,
      };
      return Promise.resolve({ ...labFriendsState });
    },
    forget: () => {
      labFriendsState = { ...labFriendsState, on: false, id: null };
      return Promise.resolve();
    },
  };
  const roleWish = wishes.get("role");
  const settingsRole = roleWish === "host" || roleWish === "guest" ? roleWish : null;
  const surroundings = new Surroundings();
  // Asked for in the address, the compact player is a layout in a window that keeps its size.
  // Otherwise its control works as it does in the app.
  const compact = new CompactPlayer(
    wishes.get("compact") !== null && made !== null ? { on: true, layoutOnly: true } : {},
  );

  let statuses = $state<PlayerStatus[]>(connected);
  let selected = $state<Player>("spotify");
  let screen = $state(untrack(() => name));
  /** pane=player (or any tab of Settings) opens Settings at that tab. */
  const settingsPane = untrack((): Pane => {
    const wanted = wishes.get("pane");
    return PANES.find((pane) => pane === wanted) ?? "profile";
  });
  let face = $state<"invite" | "player">(made?.face ?? "player");
  // `panel=control`: the Web Control panel, as the host opens it. Its buttons start the real thing.
  let panel = $state<"queue" | "add" | "sync" | "control" | "chat">(
    wishes.get("panel") === "control" ? "control" : wishes.get("panel") === "chat" ? "chat" : (made?.panel ?? "queue"),
  );
  let joinText = $state(untrack(() => (name === "join" ? "" : "K7VX4P")));
  let quitAsked = $state(wishes.get("quit") !== null);
  let closeAsked = $state(wishes.get("close") !== null);

  function nothing(): void {}

  // The environment follows the Pod as it does in the app. A Pod that is shown paused has
  // played before, so its artwork is on from the first look.
  let first = true;
  $effect(() => {
    if (pod === null) {
      // No Pod, no artwork: the window goes back to Sunrise, as it does in the app.
      surroundings.follow(null, art);
      return;
    }
    const view = pod.view;
    if (first) {
      first = false;
      const item = view.stage === "over" ? null : view.queue.current;
      if (item !== null && view.playback.timeline.state === "paused") surroundings.began(item, art);
    }
    surroundings.follow(view, art);
  });

  onMount(() => {
    // The host's picture, as a chosen one travels in a Pod: `picture=1` in the address.
    if (wishes.get("picture") !== null && pod !== null) {
      pod.view = { ...pod.view, pictures: [{ of: 0, webp_base64: madeBy.slice(madeBy.indexOf(",") + 1) }] };
    }
    // Everybody's picture but the third seat's, which keeps its initial: `faces=1` in the address
    // (the native laboratory's `faces=1` gives the same seats the same picture).
    if (wishes.get("faces") !== null && pod !== null) {
      const webp = madeBy.slice(madeBy.indexOf(",") + 1);
      pod.view = {
        ...pod.view,
        pictures: ([0, 1, 3, 4, 5, 6, 7] as ParticipantId[]).map((of) => ({ of, webp_base64: webp })),
      };
    }
    // Made-up people on real services, for pictures of Orca shown outside the project:
    // `sample=1` in the address. Nobody real, and no account, is in them.
    if (wishes.get("sample") !== null && pod !== null) {
      const view = pod.view;
      pod.view = {
        ...view,
        host: view.host === null ? null : { ...view.host, name: "Robin", provider: "spotify" },
        guests: view.guests.map((guest, at) => ({
          ...guest,
          name: ["Kai", "Ren"][at] ?? guest.name,
          provider: "tidal" as const,
        })),
        player: { ...view.player, provider: "spotify" },
      };
    }
    // A Pod of three, `three=1`, or of any size up to eight, `people=<n>`, and with `long=1`
    // every name 40 characters long: for checking that the row of people and the end question
    // fit.
    const people = wishes.get("three") !== null ? 3 : Number(wishes.get("people") ?? 0);
    if (people > 2 && pod !== null) {
      const view = pod.view;
      const first = view.guests[0] ?? view.host;
      const names = ["Kai", "Ren", "Ash", "Kit", "Lee", "Max", "Ivy"];
      if (first !== null) {
        const guests = view.guests.filter((guest) => guest.id === 1);
        for (let at = guests.length; at < Math.min(people, SEATS) - 1; at += 1) {
          guests.push({
            ...first,
            id: (at + 1) as ParticipantId,
            name: names[at] ?? first.name,
            provider: (["spotify", "youtube_music", "tidal", "qobuz", "apple_music", "soundcloud"] as const)[at % 6] ?? "spotify",
            avatar: { hue: (40 + 47 * at) % 360 },
            presence: "here" as const,
          });
        }
        pod.view = { ...view, guests };
      }
    }
    // Handing the Pod to a guest (2.5.5). `offer=you`: the host offers this side the Pod, for a
    // guest's state such as `guest`. `offer=<seat>`: this side, the host, has offered it to
    // that guest. `offer=update`: somebody runs an older Orca, so the item is off.
    const offer = wishes.get("offer");
    if (offer !== null && pod !== null) {
      const view = pod.view;
      if (offer === "update") pod.view = { ...view, can_offer: "needs_update" };
      else if (offer === "you") pod.view = { ...view, offer: view.you, can_host: true };
      else if (/^[1-7]$/.test(offer)) pod.view = { ...view, offer: Number(offer) as ParticipantId };
    }
    // `recap=1`: the end of the Pod, for the card on the standby screen (lib/recap.ts). The
    // laboratory's End Pod leaves nothing to end, so the page is given `window.__end()`, which
    // does to the view what the program's leave does: the Pod over, by the host's end. A press
    // in the picture script calls it once the Pod has stood open, as the card is built from
    // that last open view.
    if (wishes.get("recap") !== null && pod !== null) {
      (window as unknown as { __end?: () => void }).__end = () => {
        const view = pod.view;
        pod.view = {
          ...view,
          stage: "over",
          over: view.role === "host" ? { kind: "ended", reason: "host_ended" } : { kind: "left" },
        };
      };
    }
    // `orcaid=1`: everybody in the Pod has an Orca id, for the people row's Add friend (with
    // friends on, which a stub of the program's answers gives the page).
    if (wishes.get("orcaid") !== null && pod !== null) {
      const view = pod.view;
      pod.view = {
        ...view,
        host: view.host === null ? null : { ...view.host, orca_id: `orca-seat-${view.host.id}` },
        guests: view.guests.map((guest) => ({ ...guest, orca_id: `orca-seat-${guest.id}` })),
      };
    }
    // What is wrong with playback on this side, for the line under the stage's names:
    // `fail=<kind>` (unavailable, player, timeout, mismatch, other) is a track the player did
    // not load, `absent=1` a player that is not running, `independent=1` a side that does not
    // follow the Pod.
    // `longtitle=1`: the track that plays has a title of many words, for the stage's two lines
    // and the clamp that cuts the second (`-webkit-line-clamp`).
    if (wishes.get("longtitle") !== null && pod !== null) {
      const view = pod.view;
      const current = view.queue.current;
      if (current !== null) {
        const title = "A very long title that goes on and on, past the width of the stage and well beyond a second line of the title, so that it has to be cut";
        pod.view = { ...view, queue: { ...view.queue, current: { ...current, track: { ...current.track, title } } } };
      }
    }
    const fail = wishes.get("fail");
    if (fail !== null && pod !== null) {
      const view = pod.view;
      pod.view = { ...view, playback: { ...view.playback, failure: fail as LoadFailure } };
    }
    if (wishes.get("absent") !== null && pod !== null) {
      const view = pod.view;
      pod.view = { ...view, player: { ...view.player, state: "absent" } };
    }
    if (wishes.get("independent") !== null && pod !== null) {
      const view = pod.view;
      pod.view = { ...view, player: { ...view.player, follow: "independent" } };
    }
    if (wishes.get("long") !== null && pod !== null) {
      const long =(stem: string): string => `${stem}${"x".repeat(40)}`.slice(0, 40);
      const view = pod.view;
      pod.view = {
        ...view,
        host: view.host === null ? null : { ...view.host, name: long("Robin") },
        guests: view.guests.map((guest) => ({ ...guest, name: long(guest.name) })),
      };
    }
    // `like=<id>&likeon=<spotify|tidal>&liketitle=<title>&likeby=<artist>`: the playing track is
    // that track on that player (TIDAL when `likeon` is left out), so the heart beside it works against the signed-in account, with nothing
    // playing anywhere. For a live test of liking, on the owner's word.
    const likeId = wishes.get("like");
    if (likeId !== null && pod !== null && pod.view.queue.current !== null) {
      const view = pod.view;
      const current = view.queue.current!;
      pod.view = {
        ...view,
        player: { ...view.player, provider: wishes.get("likeon") === "spotify" ? "spotify" : "tidal" },
        queue: {
          ...view.queue,
          current: {
            ...current,
            track: {
              ...current.track,
              title: wishes.get("liketitle") ?? current.track.title,
              artists: wishes.get("likeby") === null ? current.track.artists : [wishes.get("likeby")!],
              version: null,
            },
            mine: { ...current.mine, lookup: "ready", id: likeId },
          },
        },
      };
    }
    if (late && pod !== null) {
      const address = (on: boolean) => (item: Item): Item => ({
        ...item,
        mine: { ...item.mine, artwork: on ? `lab:${item.id}` : null },
      });
      const withArt = (on: boolean): void => {
        const view = pod.view;
        pod.view = {
          ...view,
          queue: {
            ...view.queue,
            current: view.queue.current === null ? null : address(on)(view.queue.current),
            upcoming: view.queue.upcoming.map(address(on)),
          },
        };
      };
      withArt(false);
      setTimeout(() => withArt(true), 2000);
    }
    // The app gets a new view about once a second, with new objects for the same tracks:
    // `tick=1` does the same, so that what an update redraws can be seen.
    let ticking: ReturnType<typeof setInterval> | undefined;
    if (wishes.get("tick") !== null && pod !== null) {
      ticking = setInterval(() => {
        pod.view = structuredClone($state.snapshot(pod.view));
      }, 1000);
    }
    if (name === "home-tidal") selected = "tidal";
    if (name === "home-closed") {
      statuses = [
        { player: "spotify", presence: "not_running" },
        { player: "tidal", presence: "running" },
      ];
    }
    // The player menu, open, so that it can be looked at without a hand on the mouse.
    if (name === "home-menu") document.getElementById("player-menu")?.showPopover();
    // The shell shows the window once the interface reports in. A browser has no shell.
    if ("__TAURI_INTERNALS__" in window) void shell.interfaceReady();
    return () => {
      clearInterval(ticking);
      surroundings.stop();
    };
  });

  // --- Settings wishes: licenses=1 and install=pending ------------------------------------
  // `licenses=1` has the license reader answer with a made-up text (the MIT text, as
  // scripts/notices/build.mjs prints it), so the licenses view shows without a notices file.
  // `install=pending` has the update check find version 2.6.0 that can be installed, and the
  // install never end; a download 40 percent through (3.2 of 8.0 MB) is told once it has begun.
  const LAB_LICENSES = [
    "Permission is hereby granted, free of charge, to any person obtaining a copy",
    'of this software and associated documentation files (the "Software"), to deal',
    "in the Software without restriction, including without limitation the rights",
    "to use, copy, modify, merge, publish, distribute, sublicense, and/or sell",
    "copies of the Software, and to permit persons to whom the Software is",
    "furnished to do so, subject to the following conditions:",
    "",
    "The above copyright notice and this permission notice shall be included in all",
    "copies or substantial portions of the Software.",
    "",
    'THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR',
    "IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,",
    "FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE",
    "AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER",
    "LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,",
    "OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE",
    "SOFTWARE.",
  ].join("\n");
  const labLicenses: () => Promise<string> =
    wishes.get("licenses") !== null
      ? () => Promise.resolve(LAB_LICENSES)
      : () => Promise.reject(new Error("missing"));
  const labUpdates: {
    check: () => Promise<shell.UpdateState>;
    install: (endPod?: boolean) => Promise<void>;
  } =
    wishes.get("install") === "pending"
      ? {
          check: () => Promise.resolve({ current: build.version, latest: "2.6.0", installable: true }),
          install: () => {
            window.setTimeout(() => {
              void emit("update-progress", { step: "downloading", received: 3355443, total: 8388608 });
            }, 400);
            return new Promise<void>(() => {});
          },
        }
      : {
          check: () => Promise.resolve({ current: build.version, latest: "9.9.9", installable: false }),
          install: () => Promise.reject(new Error("debug_build")),
        };
</script>

{#snippet backdrop()}
  <Backdrop environment={surroundings.now} />
{/snippet}

{#snippet actions()}
  {#if pod !== null}
    <span class="bar-group" transition:screenMoves>
      <Faces view={pod.view} bind:face />
    </span>
  {/if}
{/snippet}

<Frame
  tone={surroundings.luminous ? "luminous" : "sunrise"}
  artwork={surroundings.artwork}
  bare={compact.on}
  veiled={compact.switching}
  {actions}
  {backdrop}
>
  <Surface key={pod === null ? screen : "pod"}>
  {#if pod !== null}
    <Pod
      view={pod.view}
      viewAt={pod.viewAt}
      telemetry={pod.telemetry}
      reach={ownReach ?? pod.reach}
      presets={pod.presets}
      {art}
      link={pod}
      {compact}
      bind:face
      bind:panel
      onleave={flow === null ? nothing : flowLeave}
      onjoin={nothing}
    />
  {:else if screen === "support"}
    <Support />
  {:else if screen === "type"}
    <Type />
  {:else if screen === "intro"}
    <Intro pages={wishes.has("returning") ? "new" : "all"} ondone={nothing} />
  {:else if screen === "settings"}
    <Settings
      pane={settingsPane}
      info={build}
      infoNotice={null}
      name="Bash"
      {statuses}
      {selected}
      notice={null}
      podRole={settingsRole}
      friendsDesk={settingsFriendsDesk}
      friendSettings={friendSettingsDesk}
      onjoinhost={() => ((window as unknown as { __joined?: number }).__joined = Date.now())}
      onname={async () =>
        wishes.get("namefail") !== null && settingsRole !== null
          ? { kept: true, why: "the host didn't answer in time" }
          : null}
      onselect={(player) => (selected = player)}
      onopen={nothing}
      desk={{
        list: () =>
          delayed(Promise.resolve([
            { player: "spotify", available: true, signedIn: true, waiting: false, throughPlayer: true },
            { player: "tidal", available: true, signedIn: false, waiting: false, throughPlayer: false },
            { player: "youtube_music", available: true, signedIn: false, waiting: false, throughPlayer: true },
            { player: "qobuz", available: true, signedIn: false, waiting: false, throughPlayer: true },
            { player: "apple_music", available: true, signedIn: false, waiting: false, throughPlayer: true },
            { player: "soundcloud", available: true, signedIn: false, waiting: false, throughPlayer: true },
          ])),
        signIn: () => Promise.resolve(),
        cancel: () => Promise.resolve(),
        signOut: () => Promise.resolve(),
      }}
      onclear={() => Promise.resolve(2)}
      updates={labUpdates}
      onlicenses={labLicenses}
      onlogs={nothing}
      onintro={nothing}
      onback={() => (screen = "home")}
    />
  {:else if screen === "friends"}
    <Friends desk={friendsDesk} onback={() => (screen = "home")} onsettings={() => (screen = "settings")} onjoinhost={nothing} />
  {:else if screen === "name"}
    <Name name="" ondone={nothing} onback={() => (screen = "home")} />
  {:else if screen === "join" || screen === "join-busy" || screen === "join-failed"}
    <Join
      bind:text={joinText}
      notice={screen === "join-failed" || flowFailed
        ? words.startFailure({ kind: "invitation" }, playerWords.names[selected])
        : null}
      busy={false}
      connecting={screen === "join-busy" || flowing}
      oncancel={flowCancel}
      onjoin={flow === null ? nothing : flowBegin}
      onaskhost={nothing}
      onback={() => (screen = "home")}
    />
  {:else}
    <Home
      version={build.version}
      {statuses}
      {selected}
      notice={null}
      failure={screen === "home-failed" || flowFailed
        ? words.startFailure({ kind: "player", detail: "no media session" }, playerWords.names[selected])
        : null}
      creating={screen === "starting" || flowing}
      oncancel={flowCancel}
      onselect={(player) => (selected = player)}
      onopen={nothing}
      onsettings={() => (screen = "settings")}
      onfriends={() => (screen = "friends")}
      oncreate={flow === null ? () => (screen = "name") : flowBegin}
      onjoin={() => (screen = "join")}
    />
  {/if}
  </Surface>

  {#if quitAsked}
    {@const role = pod?.view.role ?? "host"}
    {@const other = pod === null ? null : friend(pod.view)}
    <Question
      title={words.quitTitle(role)}
      line={role === "host" ? words.quitHost(other?.name ?? null) : words.quitGuest}
      confirm={words.quitConfirm(role)}
      cancel={words.cancel}
      onconfirm={() => (quitAsked = false)}
      oncancel={() => (quitAsked = false)}
    />
  {:else if closeAsked}
    <Question
      title={words.closeTitle}
      line={words.closeLine}
      confirm={words.closeConfirm}
      cancel={words.cancel}
      onconfirm={() => (closeAsked = false)}
      oncancel={() => (closeAsked = false)}
    />
  {/if}
  {#if screen === "crash"}
    <CrashReport
      crash={{
        id: "crash-1797184937812.txt",
        when_ms: 1797184937812,
        kind: "panic",
        text: "Orca 1.2.0 ended by a panic\nwhere: apps/desktop/src-tauri/src/pod.rs:812\nmessage: an example",
      }}
      ondone={nothing}
    />
  {:else if screen === "logs"}
    <SendLogs onclose={nothing} />
  {/if}
</Frame>

<style>
</style>
