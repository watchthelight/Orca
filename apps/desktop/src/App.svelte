<!-- <wtl> project: orca | file: apps/desktop/src/App.svelte | author: watchthelight </wtl> -->
<!-- The main window as it really is: the screens, filled with what the shell reports. Outside
     a Pod that is the start, the settings and the two short steps before a Pod. In one, the
     Pod is the screen, and the cover of what plays is the light behind it. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Frame from "./chrome/Frame.svelte";
  import * as frame from "./chrome/window";
  import { noArt, shellArt, type ArtSource } from "./lib/art";
  import { CompactPlayer } from "./lib/compact.svelte";
  import Surface from "./ui/Surface.svelte";
  import { screen as screenMoves } from "./lib/enter";
  import { overReason, refusalWords } from "./lib/standing";
  import { onInvitationOpened, onLeaveAsked } from "./lib/events";
  import type { AppInfo } from "./lib/info";
  import { choose, isPlayer, type Player, type PlayerStatus } from "./lib/players";
  import { friend, others, people, SEATS, type PodView } from "./lib/pod";
  import { recapOf, type Recap } from "./lib/recap";
  import { discordPresence } from "./lib/discord.svelte";
  import {
    nameFits,
    storedHue,
    storedName,
    storedPlayer,
    storeName,
    storePlayer,
    introStillOwed,
    storeIntroSeen,
    storeTrayTold,
    trayTold,
  } from "./lib/profile";
  import { Session } from "./lib/session.svelte";
  import * as shell from "./lib/shell";
  import { keep } from "./lib/known";
  import { warmPicture } from "./ui/PictureChoice.svelte";
  import { updateChecks } from "./lib/profile";
  import { startLiveSky, stopLiveSky } from "./lib/livesky";
  import { Surroundings } from "./lib/surroundings.svelte";
  import Backdrop from "./pod/Backdrop.svelte";
  import Faces from "./pod/Faces.svelte";
  import Home from "./screens/Home.svelte";
  import Intro from "./screens/Intro.svelte";
  import Join from "./screens/Join.svelte";
  import Friends from "./screens/Friends.svelte";
  import { friends as friendWords } from "./strings/friends";
  import Name from "./screens/Name.svelte";
  import Pod from "./screens/Pod.svelte";
  import Settings from "./screens/Settings.svelte";
  import Standby from "./screens/Standby.svelte";
  import type { NameResult } from "./lib/settings";
  import { paneFor, type Entry, type Pane } from "./lib/settings";
  import { reducedMotion } from "./lib/motion";
  import { startRemoteTheme } from "./lib/remotetheme";
  import { players as playerWords } from "./strings/players";
  import { pod as podWords } from "./strings/pod";
  import { settings as settingsWords } from "./strings/settings";
  import CrashReport from "./ui/CrashReport.svelte";
  import Icon from "./ui/Icon.svelte";
  import Question from "./ui/Question.svelte";
  import PictureChoice from "./ui/PictureChoice.svelte";
  import SendLogs from "./ui/SendLogs.svelte";

  /** How often the players are looked for while the window is on screen. */
  const LOOK_EVERY_MS = 2500;
  /** The longest the window is held back for its first facts. */
  const FIRST_FACTS_MS = 600;

  const session = new Session();
  const surroundings = new Surroundings();
  const compact = new CompactPlayer();

  let screen = $state<"home" | "settings" | "name" | "join" | "friends">("home");
  /** What the name was asked for, and so what follows it. */
  let after = $state<"create" | "join">("create");
  let info = $state<AppInfo | null>(null);
  let infoNotice = $state<string | null>(null);
  let statuses = $state<PlayerStatus[] | null>(null);
  let notice = $state<string | null>(null);
  let picked = $state<Player | null>(storedPlayer());
  let name = $state(storedName());
  /** A Pod is being created or joined, and the shell has not answered yet. */
  let starting = $state<"create" | "join" | null>(null);
  /** The start in flight was given up. Nothing shows it any more, and the next waits for it. */
  let abandoned = $state(false);
  /** The last Pod is still saying goodbye. */
  let closing = $state(false);
  let createNotice = $state<string | null>(null);
  let joinNotice = $state<string | null>(null);
  let joinText = $state("");
  /** An invitation link that was opened outside Orca and is not in the code field yet. */
  let opened = $state<string | null>(null);
  /** End Pod was chosen on the tray icon with somebody else in the Pod, and is not answered. */
  let leaveAsked = $state(false);
  let face = $state<"invite" | "player">("invite");
  let art = $state.raw<ArtSource>(noArt);
  /** The intro: all of it for somebody new, its new pages for somebody who saw an earlier one. */
  let introOwes = $state(introStillOwed());
  const showIntro = $derived(introOwes !== "none");
  /** Settings opened from inside a Pod, over the Pod screen. */
  let podSettings = $state(false);
  /** The category Settings opens at, and the screen Back returns to (lib/settings.ts). */
  let settingsPane = $state<Pane>("profile");
  let settingsFrom = $state<"home" | "friends">("home");
  /** Puts focus and scroll back where they were when Settings was opened. */
  let settingsReturn: (() => void) | null = null;

  /** What had focus and what was scrolled on the screen being left, to give back on return. */
  function remember(): () => void {
    const had = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const label = had?.getAttribute("aria-label") ?? null;
    const text = had?.textContent?.trim() ?? "";
    const tag = had?.tagName ?? "BUTTON";
    const scrolls = Array.from(document.querySelectorAll<HTMLElement>(".screens *"))
      .filter((element) => element.scrollTop > 0 && element.classList.length > 0)
      .map((element) => ({ name: element.classList[0]!, top: element.scrollTop }));
    return () => {
      // The screen comes back with its own transition: wait for it to stand alone first.
      setTimeout(() => {
        for (const { name, top } of scrolls) document.querySelector<HTMLElement>(`.${name}`)?.scrollTo(0, top);
        const again = Array.from(document.querySelectorAll<HTMLElement>(tag)).find((element) =>
          label !== null ? element.getAttribute("aria-label") === label : element.textContent?.trim() === text,
        );
        (again ?? document.querySelector<HTMLElement>(".screens button"))?.focus({ preventScroll: true });
      }, reducedMotion() ? 0 : 320);
    };
  }

  function openSettings(entry: Entry): void {
    settingsPane = paneFor(entry);
    settingsReturn = remember();
    if (entry === "pod" || (entry === "update" && view !== null)) {
      podSettings = true;
    } else {
      settingsFrom = entry === "friends" ? "friends" : "home";
      screen = "settings";
    }
  }

  function closeSettings(): void {
    if (podSettings) podSettings = false;
    else screen = settingsFrom;
    settingsReturn?.();
    settingsReturn = null;
  }
  let sendingLogs = $state(false);
  /** A note about an earlier run that ended badly, asked about once. */
  let crash = $state<shell.CrashNote | null>(null);

  // Settings opened in a Pod close with the Pod.
  $effect(() => {
    if (view === null) podSettings = false;
  });

  const desk = {
    list: shell.accounts,
    signIn: shell.accountSignIn,
    cancel: shell.accountCancel,
    signOut: shell.accountSignOut,
  };

  /** A new picture goes to the other side of a running Pod at once. */
  /**
   * Tells the friends service who this side is now: the name, the color and the picture, while
   * friends are on. The service keeps what it was told last, and friends read it from there, so
   * a name given or changed after friends were turned on (the intro asks about friends before
   * the name) would otherwise never reach them. Sent at start too, which mends an entry that
   * was told no name by an earlier version. A failure waits for the next change or start.
   */
  async function tellFriends(): Promise<void> {
    const current = name.trim();
    if (current === "") return;
    const now = await shell.friendsState().catch(() => null);
    if (now === null || !now.on) return;
    await shell
      .friendsSet({ on: true, showOnline: now.show_online, listPod: now.list_pod, name: current, hue: storedHue() })
      .catch(() => {});
  }

  onMount(() => {
    void tellFriends();
  });

  // What Settings and the picture choices show is read once now, so that they stand complete
  // in their first frame when they are opened (lib/known.ts).
  onMount(() => {
    void keep("usage", shell.usageState).catch(() => null);
    void keep("friends-state", shell.friendsState).catch(() => null);
    void keep("discord-state", shell.discordState).catch(() => null);
    void keep("accounts", () => desk.list()).catch(() => null);
    void warmPicture(desk);
  });

  function pictureChanged(bytes: Uint8Array | null): void {
    void tellFriends();
    if (view === null || view.stage === "over") return;
    void session.send({ do: "set_picture", image: bytes === null ? null : Array.from(bytes) });
  }

  function introDone(): void {
    storeIntroSeen();
    introOwes = "none";
  }

  const selected = $derived(choose(statuses, picked));
  const view = $derived(session.view);
  const provider = $derived(view?.player.provider ?? null);
  const podPlayer = $derived(isPlayer(provider) ? provider : null);

  /**
   * A guest whose Pod has not answered yet. Connecting has no screen of its own: the screen
   * that asked stays, and its button says that it waits. A Pod that answers at once is shown
   * without anything in between.
   */
  const connecting = $derived(
    view !== null && view.role === "guest" && view.stage === "connecting" && !compact.on,
  );
  /** The Pod as far as the screens go: there once it has more to show than that it connects. */
  const inPodScreen = $derived(view !== null && !connecting);

  /**
   * The Pod this side just ended or left, as it stood, with its card (lib/recap.ts). The host
   * who ends a Pod and a guest who leaves one never see the Pod's own last screen, which is
   * where the others get the card: for them it is shown here, before Home.
   */
  let ended = $state<{ view: PodView; recap: Recap } | null>(null);

  /**
   * Which screen is up. A change of it is one movement (ui/Surface.svelte); a change inside a
   * screen does not count. Creating and connecting are not screens: Home and Join carry them.
   */
  const screenKey = $derived(
    inPodScreen
      ? podSettings
        ? "pod-settings"
        : "pod"
      : connecting
        ? "join"
        : showIntro
          ? "intro"
          : ended !== null && screen === "home"
            ? "pod-over"
            : screen,
  );

  // The card of a Pod this side ended or left stands until Home is pressed, and gives way to
  // whatever else comes up: a new Pod, or another screen.
  $effect(() => {
    if (ended !== null && (view !== null || screen !== "home")) ended = null;
  });

  // A try to join that the host turned down, or that never reached the host, ends where it
  // began: on the code field, with the reason under it. It never was a Pod on this side, so
  // it gets no screen of its own.
  let reached = false;
  $effect(() => {
    const now = view;
    if (now === null) {
      reached = false;
      return;
    }
    if (now.stage === "open" || now.stage === "away") reached = true;
    const over = now.over;
    if (now.role !== "guest" || now.stage !== "over" || over === null || reached) return;
    if (over.kind !== "refused" && over.kind !== "unreachable" && over.kind !== "unanswered") return;
    joinNotice = overReason(now);
    void leave("join");
  });

  // Covers come from wherever the Pod's player gets them, and are let go with the Pod.
  $effect(() => {
    const of = provider;
    let gone = false;
    let mine: ArtSource = noArt;
    if (isPlayer(of)) {
      mine = shellArt(of);
    } else if (of === "simulated" && import.meta.env.DEV) {
      // The simulated player has no covers. On the development server it borrows the
      // laboratory's drawings, so the artwork environment can be seen without a real player.
      void import("./lab/art").then(({ labArt }) => {
        if (!gone) art = labArt;
      });
    }
    art = mine;
    return () => {
      gone = true;
      mine.release();
    };
  });

  // A Pod that is new to this window opens on the player, also for a host who is alone in it:
  // they can add tracks and play before anyone joins. The invitation is one press away, in the
  // title bar and in the empty seat of the people row.
  let inPod = false;
  $effect(() => {
    const now = view;
    if (now !== null && !inPod) {
      face = "player";
    }
    inPod = now !== null;
  });

  // The environment follows the Pod: the artwork of what plays, or Sunrise.
  $effect(() => surroundings.follow(view, art));

  // What was typed into the code field has done its work once the Pod is open.
  $effect(() => {
    if (view?.stage === "open") joinText = "";
  });

  // A question about ending a Pod goes with that Pod, however the Pod came to its end.
  $effect(() => {
    if (view === null || view.stage === "over") leaveAsked = false;
  });

  // The window was asked to close during a Pod and the shell left it open, once per run.
  // Somebody who has read where Orca goes is not asked again: the window closes, which this
  // time sends it to the tray. Without a Pod there is nothing to say.
  let told = $state(trayTold());
  const closeAsked = $derived(
    session.closeAsked && !told && view !== null && view.stage !== "over",
  );
  $effect(() => {
    if (!session.closeAsked || closeAsked) return;
    session.closeAsked = false;
    if (view !== null && view.stage !== "over") void frame.close();
  });

  /** The answer to the question about closing the window. It is not asked a second time. */
  function closeAnswered(close: boolean): void {
    session.closeAsked = false;
    storeTrayTold();
    told = true;
    if (close) void frame.close();
  }

  // The compact player is a face of a Pod. Without a Pod, and for a question that has to be
  // read and answered, the window is the full one again. The shell brings the window up for
  // each of those questions, so the change is seen.
  const question = $derived(
    session.quitAsked ||
      closeAsked ||
      (view !== null &&
        view.stage !== "over" &&
        ((opened !== null && starting === null) || leaveAsked)),
  );
  $effect(() => {
    if (compact.on && (view === null || question)) void compact.show(false);
  });

  // A link that was opened outside Orca goes into the code field and no further: whoever wrote
  // the link chose where it leads, so nobody is contacted before Join is pressed. A Pod that
  // is running is not left for it. The question at the end of this file asks first.
  $effect(() => {
    const link = opened;
    if (link === null || starting !== null || closing) return;
    if (view !== null && view.stage !== "over") return;
    follow(link);
  });

  function select(player: Player): void {
    picked = player;
    storePlayer(player);
  }

  async function look(): Promise<void> {
    try {
      statuses = await shell.playerStatus();
      notice = null;
    } catch (error) {
      statuses = null;
      notice = playerWords.unreadable(shell.reason(error));
    }
  }

  async function open(player: Player): Promise<void> {
    try {
      await shell.openPlayer(player);
      await look();
    } catch (error) {
      notice = playerWords.notOpened(playerWords.names[player], shell.reason(error));
    }
  }

  async function restart(player: Player): Promise<void> {
    try {
      await shell.restartPlayer(player);
      await look();
    } catch (error) {
      notice = playerWords.notRestarted(playerWords.names[player], shell.reason(error));
    }
  }

  async function about(): Promise<void> {
    try {
      info = await shell.appInfo();
    } catch (error) {
      infoNotice = settingsWords.unreadable(shell.reason(error));
    }
  }

  function wantCreate(): void {
    createNotice = null;
    if (nameFits(name)) {
      void start(null);
    } else {
      after = "create";
      screen = "name";
    }
  }

  function wantJoin(): void {
    joinNotice = null;
    if (nameFits(name)) {
      screen = "join";
    } else {
      after = "join";
      screen = "name";
    }
  }

  /** Asks the host of a listed Pod, or a friend's, to let this person in. */
  async function askHost(host: string): Promise<void> {
    joinNotice = null;
    if (!nameFits(name)) {
      after = "join";
      screen = "name";
      return;
    }
    screen = "join";
    try {
      const invitation = await shell.listedAsk(host);
      await start(invitation);
    } catch (error) {
      joinNotice = friendWords.failed(shell.reason(error));
    }
  }

  /** Asks the shell for a link that was opened outside Orca. */
  async function collect(): Promise<void> {
    try {
      opened = (await shell.takeInvitation()) ?? opened;
    } catch (error) {
      console.error("could not ask the shell for an opened invitation link", error);
    }
  }

  /** Puts an opened link into the code field and shows it, out of a Pod if there is one. */
  function follow(link: string): void {
    opened = null;
    joinText = link;
    if (view === null) wantJoin();
    else void leave("join");
  }

  function named(value: string): void {
    name = value;
    storeName(value);
    void tellFriends();
    if (screen !== "name") return;
    if (after === "create") {
      screen = "home";
      void start(null);
    } else {
      screen = "join";
    }
  }

  /** A name saved in Settings: kept on this computer and, in a Pod, shown there at once through
   * the engine's rename. Resolves with null, or with whether it was kept here and why the Pod
   * did not take it, in words (screens/Settings.svelte words the two cases apart). */
  async function renamed(value: string): Promise<NameResult> {
    try {
      storeName(value);
    } catch (error) {
      return { kept: false, why: shell.reason(error) };
    }
    name = value;
    void tellFriends();
    if (view === null || view.stage === "over") return null;
    const refusal = await session.send({ do: "rename", name: value });
    return refusal === null ? null : { kept: true, why: refusalWords(view, refusal) };
  }

  /** Creates a Pod, or joins the one `invitation` names. */
  async function start(invitation: string | null): Promise<void> {
    if (starting !== null || closing) return;
    const player = selected;
    starting = invitation === null ? "create" : "join";
    const failure = await session.start({ player, name, hue: storedHue() }, invitation);
    starting = null;
    if (abandoned) {
      // Given up while the shell was at it. Whatever came of it is not shown.
      abandoned = false;
      return;
    }
    if (failure === null) return;
    const why = podWords.startFailure(failure, playerWords.names[player]);
    if (invitation === null) {
      createNotice = why;
      screen = "home";
    } else {
      joinNotice = why;
      screen = "join";
    }
  }

  /**
   * Gives up a Pod that is being created or joined. The screen is free at once. The shell may
   * still be at it: the session closes what it makes, and the next start waits for that.
   */
  async function cancelStart(): Promise<void> {
    if (view !== null) {
      await leave("join");
      return;
    }
    if (starting === null || abandoned) return;
    abandoned = true;
    await session.close();
  }

  /**
   * Leaves or ends the Pod and shows `next`. On the way home from a Pod in which a track
   * played, the Pod's card comes first, and Home when it is closed.
   */
  async function leave(next: "home" | "join"): Promise<void> {
    leaveAsked = false;
    const last = view !== null && view.stage === "open" ? view : null;
    const recap = next === "home" && last !== null ? recapOf(last) : null;
    screen = next;
    closing = true;
    // The Pod is gone from the page as soon as this is called, before the shell has answered.
    const closed = session.close();
    ended = last === null || recap === null ? null : { view: { ...last, stage: "over", over: { kind: "left" } }, recap };
    await closed;
    closing = false;
  }

  /**
   * Leave Pod or End Pod was chosen on the tray icon. A host who is not alone is asked first,
   * as on the Pod screen. The shell has brought the window up, so what follows can be seen.
   */
  function wantLeave(): void {
    if (view === null || view.stage === "over" || closing) return;
    session.quitAsked = false;
    if (view.role === "host" && friend(view) !== null) leaveAsked = true;
    else void leave("home");
  }

  /** A newer version the automatic check found (Settings, "Check for updates automatically"). */
  let available = $state<shell.UpdateState | null>(null);
  const DAY_MS = 24 * 3600 * 1000;

  async function lookForUpdate(): Promise<void> {
    if (!updateChecks()) return;
    try {
      const found = await shell.updateCheck();
      available = found.latest !== null ? found : null;
    } catch {
      // No answer now; the next look is in a day, and the button in Settings still works.
    }
  }

  $effect(() => {
    void untrack(lookForUpdate);
    const daily = setInterval(() => void lookForUpdate(), DAY_MS);
    return () => clearInterval(daily);
  });

  function openUpdate(): void {
    openSettings("update");
  }

  // Orca in Discord's activity status, when the listener turned it on (crates/app/src/discord.rs):
  // plain Orca, or "In a Pod" with the head count while a Pod is open. Counts only, no names.
  const headCount = $derived(
    view === null || (view.stage !== "open" && view.stage !== "away") ? null : people(view).length,
  );
  $effect(() => {
    const count = headCount;
    void shell.discordSet(discordPresence.on, count === null ? null : [count, SEATS]).catch(() => {});
  });

  // The phone of Web Control wears the window's look, live (lib/remotetheme.ts).
  onMount(startRemoteTheme);

  // The live sky follows the sun while the app runs (lib/livesky.ts).
  onMount(() => {
    startLiveSky();
    return stopLiveSky;
  });

  onMount(() => {
    // The window is shown once this screen has its first facts, so it does not open half
    // filled. A shell that is slow to answer holds it back for a moment at most. The wait is
    // on answers, never on a frame: a hidden window is not given one.
    shell.crashPending().then(
      (found) => (crash = found),
      () => {},
    );
    const first = Promise.allSettled([
      about(),
      look(),
      session.attach(),
      collect(),
      compact.settle(),
    ]);
    const patience = new Promise((resolve) => setTimeout(resolve, FIRST_FACTS_MS));
    void Promise.race([first, patience]).then(() =>
      shell.interfaceReady().catch((error: unknown) => {
        console.error("could not tell the shell that the interface is ready", error);
      }),
    );

    // The players are looked for only while the window can be seen.
    let timer: ReturnType<typeof setInterval> | undefined;
    function watch(): void {
      clearInterval(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      void look();
      timer = setInterval(() => void look(), LOOK_EVERY_MS);
    }
    document.addEventListener("visibilitychange", watch);
    watch();

    // What the shell announces: a link that was opened while Orca runs, which is then asked
    // for, and a wish to leave the Pod that was made on the tray icon.
    let unhear: (() => void)[] = [];
    let gone = false;
    void Promise.all([onInvitationOpened(() => void collect()), onLeaveAsked(wantLeave)]).then(
      (stops) => {
        if (gone) for (const stop of stops) stop();
        else unhear = stops;
      },
    );
    return () => {
      gone = true;
      for (const stop of unhear) stop();
      clearInterval(timer);
      document.removeEventListener("visibilitychange", watch);
      session.detach();
      surroundings.stop();
    };
  });

  /** The other people in the Pod as one phrase, or null when nobody else is in. */
  function othersNamed(of: PodView): string | null {
    const names = others(of).map((person) => person.name);
    return names.length === 0 ? null : podWords.together(names);
  }
</script>

{#snippet backdrop()}
  <Backdrop environment={surroundings.now} />
{/snippet}

{#snippet actions()}
  {#if available !== null && available.latest !== null && !showIntro && !podSettings && screen !== "settings"}
    <button
      class="button button--quiet corner app__update"
      type="button"
      aria-label={settingsWords.updateAvailable(available.latest)}
      title={settingsWords.updateAvailable(available.latest)}
      onclick={openUpdate}
    >
      <Icon name="update" />
    </button>
  {/if}
  {#if view !== null && inPodScreen}
    <!-- What the bar offers in a Pod comes and goes with the Pod's screen, in the same time. -->
    <span class="bar-group" transition:screenMoves>
      {#if !podSettings}
        <Faces {view} bind:face />
      {/if}
      <button
        class="button button--quiet corner app__settings"
        type="button"
        aria-label={settingsWords.title}
        aria-pressed={podSettings}
        onclick={() => (podSettings ? closeSettings() : openSettings("pod"))}
      >
        <Icon name="settings" />
      </button>
    </span>
  {/if}
{/snippet}

{#snippet settings(back: () => void)}
  <Settings
    pane={settingsPane}
    {info}
    {infoNotice}
    {name}
    {statuses}
    {selected}
    {notice}
    onname={renamed}
    onselect={select}
    onopen={open}
    {desk}
    onclear={shell.clearMatches}
    updates={{ check: shell.updateCheck, install: shell.updateInstall, found: available }}
    onlicenses={shell.licenseNotices}
    onlogs={() => (sendingLogs = true)}
    onintro={() => {
      podSettings = false;
      screen = "home";
      introOwes = "all";
    }}
    onpicture={pictureChanged}
    podRole={view === null ? null : view.role}
    onback={back}
    onjoinhost={(host) => {
      back();
      void askHost(host);
    }}
  />
{/snippet}

{#snippet introPicture()}
  <PictureChoice {desk} {name} hue={storedHue()} onchanged={pictureChanged} centered />
{/snippet}

<Frame
  tone={surroundings.luminous ? "luminous" : "sunrise"}
  artwork={surroundings.artwork}
  bare={compact.on}
  veiled={compact.switching}
  {actions}
  {backdrop}
>
  <Surface key={screenKey}>
  {#if view !== null && inPodScreen && podSettings}
    {@render settings(closeSettings)}
  {:else if view !== null && inPodScreen}
    <Pod
      {view}
      viewAt={session.viewAt}
      telemetry={session.telemetry}
      reach={session.reach}
      presets={session.presets}
      {art}
      link={session}
      {compact}
      bind:face
      onleave={() => void leave("home")}
      onjoin={() => void leave("join")}
      onopenplayer={podPlayer === null ? undefined : () => void open(podPlayer)}
    />
  {:else if showIntro && !connecting}
    <Intro pages={introOwes === "new" ? "new" : "all"} picture={introPicture} ondone={introDone} />
  {:else if screen === "settings" && !connecting}
    {@render settings(closeSettings)}
  {:else if screen === "name" && !connecting}
    <Name {name} ondone={named} onback={() => (screen = "home")} />
  {:else if screen === "join" || connecting}
    <Join
      bind:text={joinText}
      notice={joinNotice}
      busy={closing || abandoned}
      connecting={connecting || (starting === "join" && !abandoned)}
      oncancel={() => void cancelStart()}
      onjoin={(invitation) => void start(invitation)}
      onaskhost={(host) => void askHost(host)}
      onback={() => (screen = "home")}
    />
  {:else if screen === "friends"}
    <Friends
      onback={() => (screen = "home")}
      onsettings={() => openSettings("friends")}
      onjoinhost={(host) => void askHost(host)}
    />
  {:else if ended !== null}
    <Standby view={ended.view} recap={ended.recap} onhome={() => (ended = null)} />
  {:else}
    <Home
      version={info?.version ?? null}
      {statuses}
      {selected}
      {notice}
      busy={closing || abandoned}
      creating={starting === "create" && !abandoned}
      oncancel={() => void cancelStart()}
      failure={createNotice}
      onselect={select}
      onopen={open}
      onrestart={restart}
      onsettings={() => openSettings("home")}
      onfriends={() => (screen = "friends")}
      oncreate={wantCreate}
      onjoin={wantJoin}
    />
  {/if}
  </Surface>

  {#if session.quitAsked}
    {@const role = view?.role ?? "host"}
    {@const other = view === null ? null : othersNamed(view)}
    <Question
      title={podWords.quitTitle(role)}
      line={role === "host" ? podWords.quitHost(other) : podWords.quitGuest}
      confirm={podWords.quitConfirm(role)}
      cancel={podWords.cancel}
      onconfirm={() => void shell.quitOrca()}
      oncancel={() => {
        session.quitAsked = false;
        leaveAsked = false;
      }}
    />
  {:else if opened !== null && view !== null && view.stage !== "over" && starting === null}
    {@const link = opened}
    {@const other = othersNamed(view)}
    <Question
      title={podWords.leaveTitle(view.role)}
      line={view.role === "host" ? podWords.linkHost(other) : podWords.linkGuest}
      confirm={podWords.leaveConfirm(view.role)}
      cancel={podWords.cancel}
      onconfirm={() => follow(link)}
      oncancel={() => (opened = null)}
    />
  {:else if leaveAsked && view !== null && view.stage !== "over"}
    <Question
      title={podWords.leaveTitle(view.role)}
      line={podWords.trayHost(othersNamed(view))}
      confirm={podWords.leaveConfirm(view.role)}
      cancel={podWords.cancel}
      onconfirm={() => void leave("home")}
      oncancel={() => (leaveAsked = false)}
    />
  {:else if crash !== null && !showIntro}
    <CrashReport {crash} ondone={() => (crash = null)} />
  {:else if closeAsked}
    <Question
      title={podWords.closeTitle}
      line={podWords.closeLine}
      confirm={podWords.closeConfirm}
      cancel={podWords.cancel}
      onconfirm={() => closeAnswered(true)}
      oncancel={() => closeAnswered(false)}
    />
  {/if}
  {#if sendingLogs}
    <SendLogs onclose={() => (sendingLogs = false)} />
  {/if}
</Frame>
