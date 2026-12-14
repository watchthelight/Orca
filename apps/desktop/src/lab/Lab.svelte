<!-- <wtl> project: orca | file: apps/desktop/src/lab/Lab.svelte | author: watchthelight </wtl> -->
<!-- The design laboratory: one screen in one state, so that its look can be judged on the real
     window without two people and two players. The Pod states are views a real engine made
     (fixtures/pod/). Everything else is made up, nothing here is measured, and nothing here is
     in a built page.

     The address picks the state: ?lab=playing. A Pod state takes two more wishes:
     art=muted|dark|bright|saturated|mono|warm|none for the cover of what plays, queue=N for
     how many tracks come next, and compact=1 for the compact player, in a window that was
     started at its size (ORCA_DEV_SIZE=360x160). quit=1 puts the question about quitting over
     the screen, close=1 the one about closing the window. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Frame from "../chrome/Frame.svelte";
  import type { ArtSource } from "../lib/art";
  import { CompactPlayer } from "../lib/compact.svelte";
  import type { FriendsDesk } from "../lib/friends";
  import { applySky } from "../lib/sky";
  import type { Player, PlayerStatus } from "../lib/players";
  import { friend, type Item } from "../lib/pod";
  import * as shell from "../lib/shell";
  import { Surroundings } from "../lib/surroundings.svelte";
  import Backdrop from "../pod/Backdrop.svelte";
  import Faces from "../pod/Faces.svelte";
  import Friends from "../screens/Friends.svelte";
  import Home from "../screens/Home.svelte";
  import Intro from "../screens/Intro.svelte";
  import { screenIn } from "../lib/enter";
  import madeBy from "../assets/made-by.webp?inline";
  import CrashReport from "../ui/CrashReport.svelte";
  import SendLogs from "../ui/SendLogs.svelte";
  import Join from "../screens/Join.svelte";
  import Name from "../screens/Name.svelte";
  import Pod from "../screens/Pod.svelte";
  import Settings from "../screens/Settings.svelte";
  import Standby from "../screens/Standby.svelte";
  import { players as playerWords } from "../strings/players";
  import { pod as words } from "../strings/pod";
  import Question from "../ui/Question.svelte";
  import { labArt } from "./art";
  import { build, connected } from "./fixtures";
  import { isPodState, LabPod } from "./pod.svelte";
  import Support from "./Support.svelte";

  let { state: name }: { state: string } = $props();

  const wishes = new URLSearchParams(location.search);
  // `sky=<deg>`: preview the live sky at a sun elevation in degrees (0 horizon, -6 civil dusk,
  // -18 night). For looking at the colours across a day without a place set.
  const skyWish = wishes.get("sky");
  onMount(() => {
    if (skyWish !== null) applySky(Number.parseFloat(skyWish));
  });
  const count = Number.parseInt(wishes.get("queue") ?? "", 10);
  // `lag=<ms>`: the Pod answers that much later, as a guest waits for its host.
  // `refuse=move,add`: the Pod refuses those commands, and `refuse=move:2` only the second
  // move. `ahead=1`: this side's changes to the queue show before the answer and are counted
  // as unanswered, as the engine of a guest draws them, with `answer=first` when the answer
  // is to reach the page before the view that follows from it. A script reaches the Pod as
  // `window.__lab` to act as another listener.
  const lag = Number.parseInt(wishes.get("lag") ?? "", 10);
  const pod = untrack(() =>
    isPodState(name)
      ? new LabPod(name, {
          art: wishes.get("art"),
          queue: Number.isNaN(count) ? null : count,
          lag: Number.isNaN(lag) ? null : lag,
          refuse: (wishes.get("refuse") ?? "").split(",").filter((word) => word !== ""),
          ahead: wishes.get("ahead") !== null,
          answer: wishes.get("answer") === "first" ? "first" : "last",
        })
      : null,
  );
  if (pod !== null) (window as unknown as { __lab?: LabPod }).__lab = pod;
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
  const sample = (id: string, name: string, hue: number) => ({ id, name, hue, has_picture: false });
  let asked = $state(false);
  let listed = 0;
  let removed = $state(0);
  (window as unknown as { __friends?: () => number }).__friends = () => removed;
  const friendsDesk: FriendsDesk = {
    state: () => Promise.resolve({ on: true, show_online: true, list_pod: false, id: "lab" }),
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
                hosting: { provider: "spotify", people: 2, seats: 3 },
                together: { listened_ms: 12_000_000, pods: 7, tracks: 120, first_ms: 0, last_ms: 0 },
              },
              { ...sample("f2", "A friend with a very long name that does not fit", 30), since_ms: 0, online: false, hosting: null, together: null },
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
  };
  const surroundings = new Surroundings();
  // Asked for in the address, the compact player is a layout in a window that keeps its size.
  // Otherwise its control works as it does in the app.
  const compact = new CompactPlayer(
    wishes.get("compact") !== null && pod !== null ? { on: true, layoutOnly: true } : {},
  );

  let statuses = $state<PlayerStatus[]>(connected);
  let selected = $state<Player>("spotify");
  let screen = $state(untrack(() => name));
  let face = $state<"invite" | "player">(pod?.face ?? "player");
  // `panel=control`: the Web Control panel, as the host opens it. Its buttons start the real thing.
  let panel = $state<"queue" | "add" | "sync" | "control">(
    wishes.get("panel") === "control" ? "control" : (pod?.panel ?? "queue"),
  );
  let joinText = $state(untrack(() => (name === "join" ? "" : "K7VX4P")));
  let quitAsked = $state(wishes.get("quit") !== null);
  let closeAsked = $state(wishes.get("close") !== null);

  function nothing(): void {}

  // The environment follows the Pod as it does in the app. A Pod that is shown paused has
  // played before, so its artwork is on from the first look.
  let first = true;
  $effect(() => {
    if (pod === null) return;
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
    // A full Pod, `three=1`, and with `long=1` every name 40 characters long: for checking that
    // the row of people and the end question fit.
    if (wishes.get("three") !== null && pod !== null) {
      const view = pod.view;
      const first = view.guests[0] ?? view.host;
      if (first !== null && view.guests.length < 2) {
        const second = { ...first, id: 2 as const, name: "Ren", provider: "tidal" as const, presence: "here" as const };
        pod.view = { ...view, guests: [...view.guests.filter((guest) => guest.id === 1), second] };
      }
    }
    if (wishes.get("long") !== null && pod !== null) {
      const long = (stem: string): string => `${stem}${"x".repeat(40)}`.slice(0, 40);
      const view = pod.view;
      pod.view = {
        ...view,
        host: view.host === null ? null : { ...view.host, name: long("Robin") },
        guests: view.guests.map((guest) => ({ ...guest, name: long(guest.id === 1 ? "Kai" : "Ren") })),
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
</script>

{#snippet backdrop()}
  <Backdrop environment={surroundings.now} />
{/snippet}

{#snippet actions()}
  {#if pod !== null}
    <Faces view={pod.view} bind:face />
  {/if}
{/snippet}

<Frame
  tone={surroundings.luminous ? "luminous" : "sunrise"}
  bare={compact.on}
  veiled={compact.switching}
  {actions}
  {backdrop}
>
  {#key pod === null ? screen : "pod"}
  <div class="lab-screen" in:screenIn>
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
      onleave={nothing}
      onjoin={nothing}
    />
  {:else if screen === "support"}
    <Support />
  {:else if screen === "intro"}
    <Intro ondone={nothing} />
  {:else if screen === "settings"}
    <Settings
      info={build}
      infoNotice={null}
      name="Bash"
      {statuses}
      {selected}
      notice={null}
      onname={nothing}
      onselect={(player) => (selected = player)}
      onopen={nothing}
      desk={{
        list: () =>
          Promise.resolve([
            { player: "spotify", available: true, signedIn: true, waiting: false, throughPlayer: true },
            { player: "tidal", available: true, signedIn: false, waiting: false, throughPlayer: false },
          ]),
        signIn: () => Promise.resolve(),
        cancel: () => Promise.resolve(),
        signOut: () => Promise.resolve(),
      }}
      onclear={() => Promise.resolve(2)}
      updates={{
        check: () => Promise.resolve({ current: build.version, latest: "9.9.9", installable: false }),
        install: () => Promise.reject(new Error("debug_build")),
      }}
      onlicenses={() => Promise.reject(new Error("missing"))}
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
      notice={screen === "join-failed"
        ? words.startFailure({ kind: "invitation" }, playerWords.names[selected])
        : null}
      busy={screen === "join-busy"}
      onjoin={nothing}
      onaskhost={nothing}
      onback={() => (screen = "home")}
    />
  {:else if screen === "starting"}
    <Standby view={null} />
  {:else}
    <Home
      version={build.version}
      {statuses}
      {selected}
      notice={null}
      failure={screen === "home-failed"
        ? words.startFailure({ kind: "player", detail: "no media session" }, playerWords.names[selected])
        : null}
      onselect={(player) => (selected = player)}
      onopen={nothing}
      onsettings={() => (screen = "settings")}
      onfriends={() => (screen = "friends")}
      oncreate={() => (screen = "name")}
      onjoin={() => (screen = "join")}
    />
  {/if}
  </div>
  {/key}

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
  .lab-screen {
    position: relative;
    height: 100%;
  }
</style>
