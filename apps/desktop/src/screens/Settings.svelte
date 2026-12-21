<!-- <wtl> project: orca | file: apps/desktop/src/screens/Settings.svelte | author: watchthelight </wtl> -->
<!-- Settings. It holds what this build can really change and what it can report about itself.
     A setting appears here when it works. Seven categories stand in a fixed list on the left
     and one of them fills the pane beside it (lib/settings.ts, docs/design/settings-2.0.md):
     every category is in view at 880 by 600, and the common controls of each are reached with
     one selection and no scrolling. Long texts scroll inside the pane. -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { PANES, readPlace, step, type Pane } from "../lib/settings";
  import { body as fadeIn, soft } from "../lib/enter";
  import { signInFailure, type Account, type AccountDesk } from "../lib/accounts";
  import type { BuildFacts } from "../lib/info";
  import { onUpdateProgress, type UpdateProgress } from "../lib/events";
  import { desktopShortcut, type UpdateState } from "../lib/shell";
  import { players as all, presenceOf, type Player, type PlayerStatus } from "../lib/players";
  import { MAX_NAME, nameFits, storeUpdateChecks, updateChecks } from "../lib/profile";
  import { copyText, selectText, type Copied } from "../lib/copy";
  import {
    skyLive,
    storeSkyLive,
    skyPlace,
    storeSkyPlace,
    clearSkyPlace,
  } from "../lib/profile";
  import { coverLight } from "../lib/coverlight.svelte";
  import { refreshLiveSky, releaseSky } from "../lib/livesky";
  import { brand } from "../strings/brand";
  import { players as playerWords } from "../strings/players";
  import { pod as podWords } from "../strings/pod";
  import { settings as words } from "../strings/settings";
  import { confirm as felt } from "../strings/confirm";
  import Confirm from "../ui/Confirm.svelte";
  import privacyText from "../../../../docs/legal/privacy.md?raw";
  import termsText from "../../../../docs/legal/terms.md?raw";
  import { reason as why, usageSet, usageState, skyLocate, type UsageState } from "../lib/shell";
  import { friendsForget, friendsSet, friendsState, discordState, type DiscordState } from "../lib/shell";
  import { discordPresence } from "../lib/discord.svelte";
  import type { FriendSettingsDesk, FriendsDesk, FriendsState } from "../lib/friends";
  import { friends as friendWords } from "../strings/friends";
  import SettingsFriends from "./SettingsFriends.svelte";
  import { intro } from "../strings/intro";
  import { help, SUPPORT_EMAIL } from "../strings/help";
  import Doc from "../ui/Doc.svelte";
  import PictureChoice, { pictureKnown } from "../ui/PictureChoice.svelte";
  import { keep, know, known } from "../lib/known";
  import { storedHue } from "../lib/profile";
  import { picture as pictureWords } from "../strings/picture";
  import type { NameResult } from "../lib/settings";
  import Icon from "../ui/Icon.svelte";
  import Question from "../ui/Question.svelte";
  import ProviderMark from "../ui/ProviderMark.svelte";

  let {
    info,
    infoNotice,
    name,
    statuses,
    selected,
    notice,
    onname,
    onselect,
    onopen,
    desk,
    onclear,
    onlicenses,
    updates,
    onlogs,
    onintro,
    onpicture,
    podRole = null,
    onback,
    onjoinhost,
    pane: startPane = "profile",
    friendsDesk,
    friendSettings = { state: friendsState, set: friendsSet, forget: friendsForget },
  }: {
    /** Where the friends list comes from: the shell, unless the design laboratory hands in its own. */
    /** Where the friends choices are read and saved: the shell, unless the laboratory hands in its own. */
    friendSettings?: FriendSettingsDesk;
    /** Asks to join the Pod a friend hosts, from the Friends category. */
    onjoinhost?: ((id: string) => void) | undefined;
    friendsDesk?: FriendsDesk | undefined;
    /** The category shown first: the way in chooses it (lib/settings.ts, paneFor). */
    pane?: Pane;
    /** This side's part in a Pod that is on, or null: an update ends a host's Pod for everyone. */
    podRole?: "host" | "guest" | null;
    info: BuildFacts | null;
    /** Why the build details are missing, in words, or null. */
    infoNotice: string | null;
    /** The name the other person sees, or an empty text when none was given yet. */
    name: string;
    statuses: readonly PlayerStatus[] | null;
    selected: Player;
    notice: string | null;
    /** Called with a name that can be used as it is. */
    /** Keeps a name that fits, and shows it in the Pod that runs. Resolves with null, or with
     * why it was not kept or not shown, in words. */
    onname: (name: string) => Promise<NameResult>;
    onselect: (player: Player) => void;
    onopen: (player: Player) => void;
    /** The license texts that came with this copy. Rejects with "missing" when none did. */
    onlicenses: () => Promise<string>;
    /** The sign-in to the music services. */
    desk: AccountDesk;
    /** Removes the kept track matches. Resolves with how many files that was. */
    onclear: () => Promise<number>;
    /** The look at the release page and the install that may follow it. */
    updates: {
      check: () => Promise<UpdateState>;
      /** `endPod`: the person agreed to end the Pod for the update. */
    install: (endPod?: boolean) => Promise<void>;
      /** A newer version the automatic check already found, shown at once. */
      found?: UpdateState | null;
    };
    /** Opens "Send logs". */
    onlogs: () => void;
    /** Shows the intro again. */
    onintro: () => void;
    /** The kept picture changed: its bytes, or null for the color. */
    onpicture?: ((bytes: Uint8Array | null) => void) | undefined;
    onback: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let pane = $state<Pane>(startPane);
  /** Within Friends: the list, or the page of friend settings (2.1). Back to the list whenever
   *  another category is chosen. */
  let friendsView = $state<"list" | "settings">("list");
  $effect(() => {
    if (pane !== "friends") friendsView = "list";
  });
  /** The list of categories, for the arrow keys. */
  let tabs = $state<Record<string, HTMLButtonElement | undefined>>({});
  /** The pane that scrolls, and how far each category was scrolled when it was left. */
  let scroller = $state<HTMLElement | null>(null);
  const scrolled = new Map<string, number>();

  async function show(next: Pane, focus = false): Promise<void> {
    if (next === pane && inner === null) return;
    if (scroller !== null) scrolled.set(pane, scroller.scrollTop);
    pane = next;
    inner = null;
    await tick();
    scroller?.scrollTo(0, scrolled.get(next) ?? 0);
    if (focus) tabs[next]?.focus();
  }

  function keys(event: KeyboardEvent): void {
    const next = step(pane, event.key);
    if (next === null) return;
    event.preventDefault();
    void show(next, true);
  }

  /** A long text shown in the pane in place of its category, with the control that opened it
   * so that Back returns there. */
  let inner = $state<"privacy" | "terms" | "licenses" | null>(null);
  /** Which page stands in the pane: a category, a long text, or the friend settings. */
  const pageKey = $derived(inner ?? (pane === "friends" ? `friends-${friendsView}` : pane));
  let innerFrom = 0;

  /**
   * Gives the keyboard focus to something in the page that now stands. One page crosses into
   * the next, so for a moment there are two, and the control that opened a page is not the
   * one that is there on the way back: it is found again by what it opens (`data-opens`).
   * Without this the focus fell to the document on Back, and Tab began at the top.
   */
  async function focusIn(selector: string): Promise<void> {
    await tick();
    const pages = Array.from(scroller?.querySelectorAll<HTMLElement>(".settings__page") ?? []);
    const standing = [...pages].reverse().find((page) => !page.inert) ?? pages.at(-1);
    standing?.querySelector<HTMLElement>(selector)?.focus({ preventScroll: true });
  }

  async function openInner(what: "privacy" | "terms" | "licenses", _from: EventTarget | null): Promise<void> {
    innerFrom = scroller?.scrollTop ?? 0;
    inner = what;
    await tick();
    scroller?.scrollTo(0, 0);
    await focusIn(".settings__heading");
  }

  async function closeInner(): Promise<void> {
    const was = inner;
    inner = null;
    await tick();
    scroller?.scrollTo(0, innerFrom);
    if (was !== null) await focusIn(`[data-opens="${was}"]`);
  }

  async function openFriendSettings(): Promise<void> {
    friendsView = "settings";
    await focusIn(".settings__heading");
  }

  async function closeFriendSettings(): Promise<void> {
    friendsView = "list";
    await focusIn('[data-opens="friend-settings"]');
  }

  /** A policy while it is shown in place of the settings. */
  const legal = $derived(inner === "privacy" || inner === "terms" ? inner : null);
  let usage = $state<UsageState | null>(known<UsageState>("usage") ?? null);
  let usageError = $state<string | null>(null);
  /** The usage choice could not be read: said so, with a way to read it again, rather than a
   * switch that looks off. */
  let usageUnread = $state(false);
  let copied = $state<Copied>("idle");
  let address = $state<HTMLElement | null>(null);

  function readUsage(): void {
    keep("usage", usageState).then(
      (found) => {
        usage = found;
        usageUnread = false;
      },
      () => {
        usage = null;
        usageUnread = true;
      },
    );
  }

  $effect(() => {
    readUsage();
  });

  // The design laboratory's own friends are never the kept ones.
  let friendsNow = $state<FriendsState | null>(
    untrack(() => (friendsDesk === undefined ? (known<FriendsState>("friends-state") ?? null) : null)),
  );
  let friendsList = $state<{ reload: () => void } | null>(null);
  let friendsBusy = $state(false);
  let friendsNotice = $state<string | null>(null);
  let forgetAsked = $state(false);
  let friendsUnread = $state(false);

  function readFriends(): void {
    (friendsDesk === undefined ? keep("friends-state", friendsState) : friendSettings.state()).then(
      (found) => {
        friendsNow = found;
        friendsUnread = false;
      },
      () => {
        friendsNow = null;
        friendsUnread = true;
      },
    );
  }

  $effect(() => {
    readFriends();
  });

  /** Saves one change to the friends choices and tells the report service. */
  async function switchFriends(
    change: Partial<{ on: boolean; showOnline: boolean; listPod: boolean; shareStats: boolean }>,
  ): Promise<void> {
    if (friendsNow === null) return;
    friendsBusy = true;
    friendsNotice = null;
    try {
      friendsNow = await friendSettings.set({
        on: change.on ?? friendsNow.on,
        showOnline: change.showOnline ?? friendsNow.show_online,
        listPod: change.listPod ?? friendsNow.list_pod,
        shareStats: change.shareStats ?? friendsNow.share_stats,
        name,
        hue: storedHue(),
      });
      if (friendsDesk === undefined) know("friends-state", friendsNow);
      feel("friends", felt.saved);
    } catch (error) {
      friendsNotice = friendWords.failed(why(error));
      friendsNow = await friendSettings.state().catch(() => null);
    }
    friendsBusy = false;
  }

  async function forgetFriends(): Promise<void> {
    forgetAsked = false;
    friendsBusy = true;
    friendsNotice = null;
    try {
      await friendSettings.forget();
      friendsNotice = friendWords.forgotten;
    } catch (error) {
      friendsNotice = friendWords.failed(why(error));
    }
    friendsNow = await friendSettings.state().catch(() => null);
    friendsBusy = false;
  }

  async function switchUsage(on: boolean): Promise<void> {
    usageError = null;
    try {
      await usageSet(on);
      feel("privacy", felt.saved);
    } catch (error) {
      usageError = intro.usageNotSaved(why(error));
    }
    usage = await usageState().catch(() => null);
  }

  /**
   * Puts a box at what is saved, once the save has come back. The box follows its value only
   * when the value changes, and after a save that failed the value is what it was while the
   * box is as it was pressed: it showed a setting as on that was off, or the other way round.
   */
  let discord = $state<DiscordState | null>(known<DiscordState>("discord-state") ?? null);
  /** Discord was asked once and the answer is in, whatever it was. */
  let discordAsked = $state(known<DiscordState>("discord-state") !== undefined);
  let discordNotice = $state<string | null>(null);
  /** Reads whether Discord has Orca, again for a few seconds after the switch moves. */
  function readDiscord(): void {
    keep("discord-state", discordState).then(
      (found) => {
        discord = found;
        discordAsked = true;
      },
      () => {
        discord = null;
        discordAsked = true;
      },
    );
  }
  $effect(() => {
    readDiscord();
    const every = setInterval(readDiscord, 2000);
    return () => clearInterval(every);
  });

  function settle(box: HTMLInputElement, saved: boolean | undefined): void {
    box.checked = saved ?? false;
  }

  /** Copies the address and says what happened. A copy Windows refused leaves it selected. */
  async function copyEmail(): Promise<void> {
    copied = (await copyText(SUPPORT_EMAIL)) ? "copied" : "failed";
    if (copied === "failed") selectText(address);
  }

  /** Where the update check stands: what the automatic check found, or nothing until asked. */
  let update = $state<
    | { step: "idle" }
    | { step: "checking" }
    | { step: "newest" }
    | { step: "found"; version: string; installable: boolean }
    | { step: "installing"; version: string }
  >(
    untrack(() =>
      updates.found?.latest != null
        ? { step: "found" as const, version: updates.found.latest, installable: updates.found.installable }
        : { step: "idle" as const },
    ),
  );

  /** Whether Orca looks for a new version by itself (lib/profile.ts). */
  let autoChecks = $state(updateChecks());
  let autoChecksNotice = $state<string | null>(null);

  let shortcut = $state<boolean | null>(null);
  let shortcutBusy = $state(false);
  let shortcutNotice = $state<string | null>(null);
  $effect(() => {
    if (pane !== "updates") return;
    let active = true;
    function readShortcut(): void {
      if (shortcutBusy) return;
      desktopShortcut().then(
        (value) => { if (active) shortcut = value; },
        () => { if (active) shortcutNotice = words.readFailed; },
      );
    }
    untrack(readShortcut);
    window.addEventListener("focus", readShortcut);
    return () => {
      active = false;
      window.removeEventListener("focus", readShortcut);
    };
  });

  async function changeShortcut(box: HTMLInputElement): Promise<void> {
    shortcutBusy = true;
    shortcutNotice = null;
    try {
      shortcut = await desktopShortcut(box.checked);
      if (shortcut !== null) feel("updates", felt.saved);
    } catch (error) {
      shortcutNotice = words.notSaved(why(error));
    } finally {
      box.checked = shortcut ?? false;
      shortcutBusy = false;
    }
  }

  const startPlace = skyPlace();
  let skyOn = $state(skyLive());
  let latField = $state(startPlace === null ? "" : String(startPlace.lat));
  let lonField = $state(startPlace === null ? "" : String(startPlace.lon));
  let skyNotice = $state<string | null>(null);
  /** Why the typed place was not kept, beside the two fields. The last good place stays. */
  let placeProblem = $state<string | null>(null);
  let locating = $state(false);

  function savePlace(): void {
    const read = readPlace(latField, lonField);
    skyNotice = null;
    if (read.kind === "both") {
      placeProblem = words.skyBoth;
      return;
    }
    if (read.kind === "range") {
      placeProblem = words.skyRange;
      return;
    }
    placeProblem = null;
    try {
      if (read.kind === "clear") {
        clearSkyPlace();
        skyNotice = words.skyCleared;
      } else {
        storeSkyPlace(read.lat, read.lon);
        skyNotice = words.skyKept(String(read.lat), String(read.lon));
        feel("sky", felt.saved);
      }
    } catch (error) {
      placeProblem = words.notSaved(why(error));
      return;
    }
    refreshLiveSky();
  }

  async function useMyLocation(): Promise<void> {
    locating = true;
    skyNotice = null;
    try {
      const [lat, lon] = await skyLocate();
      latField = lat.toFixed(4);
      lonField = lon.toFixed(4);
      storeSkyPlace(lat, lon);
      refreshLiveSky();
      skyNotice = words.skyFound;
    } catch (error) {
      skyNotice = words.skyLocateFailed(why(error));
    } finally {
      locating = false;
    }
  }
  let updateNotice = $state<string | null>(null);
  /** The last step the shell told while an install runs. */
  let progress = $state<UpdateProgress | null>(null);
  const percent = $derived(
    progress === null || progress.total === null || progress.total === 0
      ? null
      : Math.min(100, Math.round((progress.received / progress.total) * 100)),
  );

  $effect(() => {
    let stop: (() => void) | null = null;
    let gone = false;
    void onUpdateProgress((told) => (progress = told)).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      stop?.();
    };
  });

  async function checkUpdates(): Promise<void> {
    updateNotice = null;
    update = { step: "checking" };
    try {
      const found = await updates.check();
      update =
        found.latest === null
          ? { step: "newest" }
          : { step: "found", version: found.latest, installable: found.installable };
    } catch (error) {
      update = { step: "idle" };
      updateNotice = words.updateCheckFailed(error instanceof Error ? error.message : String(error));
    }
  }

  /** The update waiting for a yes to ending the Pod, while the question shows. */
  let endPodFor = $state<{ version: string; installable: boolean } | null>(null);

  async function installUpdate(version: string, installable: boolean, endPod = false): Promise<void> {
    updateNotice = null;
    progress = null;
    update = { step: "installing", version };
    try {
      // Orca starts again when this works, so nothing follows it here.
      await updates.install(endPod);
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      update = { step: "found", version, installable };
      progress = null;
      if (reason === "in_pod") endPodFor = { version, installable };
      else updateNotice = words.updateFailed(reason);
    }
  }

  /** The license texts while they are shown in place of the settings. */
  let licenses = $state<string | null>(null);
  let licenseNotice = $state<string | null>(null);

  async function showLicenses(from: EventTarget | null): Promise<void> {
    licenseNotice = null;
    try {
      licenses = await onlicenses();
      await openInner("licenses", from);
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      licenseNotice = reason === "missing" ? words.licensesMissing : words.licensesFailed(reason);
    }
  }

  let accounts = $state<Account[] | null>(known<Account[]>("accounts") ?? null);
  /** What the last sign-in or sign-out came to, when it failed. */
  let accountNotice = $state<string | null>(null);

  async function readAccounts(): Promise<void> {
    try {
      accounts = await keep("accounts", () => desk.list());
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      accountNotice = words.accountsUnreadable(reason);
    }
  }

  $effect(() => {
    void readAccounts();
  });

  async function signIn(player: Player): Promise<void> {
    accountNotice = null;
    accounts = (accounts ?? []).map((account) =>
      account.player === player ? { ...account, waiting: true } : account,
    );
    try {
      await desk.signIn(player);
      feel("accounts", felt.signedIn(playerWords.names[player]));
    } catch (error) {
      const failure = signInFailure(error);
      if (failure.kind === "busy") accountNotice = words.signInBusy;
      else if (failure.kind === "unavailable") {
        accountNotice = words.noSignInWhy(playerWords.names[player]);
      } else if (failure.kind === "failed") {
        accountNotice = words.signInFailed(playerWords.names[player], failure.detail);
      }
    }
    await readAccounts();
  }

  async function signOut(player: Player): Promise<void> {
    accountNotice = null;
    try {
      await desk.signOut(player);
      feel("accounts", felt.signedOut(playerWords.names[player]));
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      accountNotice = words.signOutFailed(playerWords.names[player], reason);
    }
    await readAccounts();
  }

  /** The services that have a sign-in. Spotify has none: Orca reaches it through its app, so
   *  it stands under Music player, with the button that opens it, and not here. */
  const signIns = $derived(accounts?.filter((account) => !account.throughPlayer) ?? null);

  /** The picture choices of Profile have their first reading. */
  let pictureReady = $state(pictureKnown());
  /**
   * Whether the tab on show has everything it reads from the shell. A tab that has not is
   * laid out and not seen, and comes in as one when it has: its lines and buttons used to
   * come one after the other and push each other around. With what the app read when it
   * started (lib/known.ts) a tab has everything in its first frame.
   */
  const paneReady = $derived(
    pane === "profile"
      ? pictureReady
      : pane === "player"
        ? accounts !== null || accountNotice !== null
        : pane === "friends"
          ? friendsNow !== null || friendsUnread
          : pane === "privacy"
            ? (usage !== null || usageUnread) && discordAsked
            : true,
  );
  /** A reading that does not come back does not keep a tab unseen for good. */
  let waitedOut = $state(false);
  $effect(() => {
    void pane;
    waitedOut = false;
    const timer = setTimeout(() => (waitedOut = true), 1500);
    return () => clearTimeout(timer);
  });

  /** A player Orca reaches through its app, whose library is out of reach until Orca opens
   *  the app itself. */
  function wantsOpening(player: Player): boolean {
    return accounts?.some((a) => a.player === player && a.throughPlayer && !a.signedIn) ?? false;
  }

  function accountState(account: Account): string {
    if (!account.available) return words.noSignIn;
    if (account.waiting) return words.waitingForBrowser;
    return account.signedIn ? words.signedIn : words.notSignedIn;
  }

  let clearing = $state(false);
  /** What the last clearing came to, in words. */
  let cleared = $state<string | null>(null);

  async function clear(): Promise<void> {
    clearing = true;
    try {
      cleared = (await onclear()) > 0 ? words.matchesCleared : words.noMatches;
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      cleared = reason === "in_pod" ? words.matchesInPod : words.matchesFailed(reason);
    } finally {
      clearing = false;
    }
  }

  // svelte-ignore state_referenced_locally
  let typed = $state(name);
  const tooLong = $derived(Array.from(typed.trim()).length > MAX_NAME);

  /** The last success, by section, so it is felt beside the section's heading. */
  let success = $state<{ at: string; said: string; stamp: number }>({ at: "", said: "", stamp: 0 });
  function feel(at: string, said: string): void {
    success = { at, said, stamp: success.stamp + 1 };
  }

  /** The name is saved in one step, with Save or Enter, and what became of it is said beside
   * the field: kept, shown in the Pod, or why not. */
  let nameNotice = $state<{ text: string; problem: boolean } | null>(null);
  let savingName = $state(false);
  // svelte-ignore state_referenced_locally
  let savedName = $state(name);
  const nameChanged = $derived(typed.trim() !== savedName.trim());

  async function saveName(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!nameFits(typed) || !nameChanged || savingName) return;
    savingName = true;
    const wanted = typed.trim();
    const result = await onname(wanted);
    savingName = false;
    // One confirmation, in the line under the field, worded by what happened: shown, kept here
    // but refused by the Pod, or not kept.
    if (result === null) {
      savedName = wanted;
      typed = wanted;
      nameNotice = { text: podRole !== null ? words.nameSavedNow : words.nameSavedNext, problem: false };
    } else if (result.kept) {
      savedName = wanted;
      typed = wanted;
      nameNotice = { text: words.nameRefused(result.why), problem: true };
    } else {
      nameNotice = { text: words.notSaved(result.why), problem: true };
    }
  }

  function stateOf(player: Player): string {
    const presence = presenceOf(statuses, player);
    return presence === null ? "" : playerWords.presence[presence];
  }
</script>

{#snippet heading(id: string, text: string, at: string, quiet = false)}
  <!-- `quiet`: a group whose name is the category's own is not named twice on screen; the name
       stays for a screen reader. -->
  <div class="settings__head" class:settings__head--quiet={quiet}>
    <h3 {id} class="settings__label" class:settings__unseen={quiet}>{text}</h3>
    <Confirm said={success.at === at ? success.said : null} stamp={success.stamp} />
  </div>
{/snippet}

<div class="settings">
  <!-- The list of categories never scrolls: Back and every category stay in view. -->
  <nav class="settings__side" aria-label={words.title}>
    <div class="settings__top">
      <button class="button button--quiet corner settings__back" type="button" aria-label={words.back} onclick={onback}>
        <Icon name="arrow-left" />
      </button>
      <h1 class="settings__title">{words.title}</h1>
    </div>
    <div class="settings__list" role="tablist" aria-orientation="vertical" tabindex="-1" onkeydown={keys}>
      <!-- The ground of the chosen category: one block that glides to the row chosen. -->
      <span class="settings__glide corner" aria-hidden="true" style:translate="0 {PANES.indexOf(pane) * 38}px"></span>
      {#each PANES as each (each)}
        <button
          bind:this={tabs[each]}
          id="settings-tab-{each}"
          class="settings__tab corner"
          type="button"
          role="tab"
          aria-selected={pane === each}
          aria-controls="settings-pane"
          tabindex={pane === each ? 0 : -1}
          onclick={() => void show(each)}
        >
          {words.panes[each]}
        </button>
      {/each}
    </div>
  </nav>

  <div
    id="settings-pane"
    class="settings__pane"
    role="tabpanel"
    aria-labelledby="settings-tab-{pane}"
    bind:this={scroller}
  >
    <div class="settings__column">
    <!-- One page gives way to the next at once: the ground in the sidebar is the one thing
         that moves, so a quick change back and forth never shows two pages at a time. -->
    <div class="settings__pages" in:soft|global>
    {#key pageKey}
    <div class="settings__page">
    {#if inner !== null}
      <header class="settings__inner">
        <button class="button button--quiet corner settings__back" type="button" aria-label={words.back} onclick={() => void closeInner()}>
          <Icon name="arrow-left" />
        </button>
        <h2 class="settings__heading" tabindex="-1">
          {inner === "licenses" ? words.licenses : inner === "privacy" ? help.privacyPolicy : help.terms}
        </h2>
      </header>
      {#if inner === "licenses"}
        <pre class="settings__licenses">{licenses}</pre>
      {:else}
        <Doc source={legal === "privacy" ? privacyText : termsText} />
      {/if}
    {:else}
      {#if pane === "friends" && friendsView === "settings"}
        <header class="settings__inner">
          <button
            class="button button--quiet corner settings__back"
            type="button"
            aria-label={words.back}
            onclick={() => void closeFriendSettings()}
          >
            <Icon name="arrow-left" />
          </button>
          <h2 class="settings__heading" tabindex="-1">{friendWords.settingsTitle}</h2>
        </header>
      {:else if pane === "friends"}
        <!-- Refresh and Friend settings stand in the title's row, so the list starts one row
             higher. -->
        <div class="settings__titlerow">
          <h2 class="settings__heading">{words.panes[pane]}</h2>
          {#if friendsNow?.on === true}
            <button class="button button--quiet corner" type="button" onclick={() => friendsList?.reload()}>
              {friendWords.refresh}
            </button>
          {/if}
          <button class="button button--line corner" type="button" data-opens="friend-settings" onclick={() => void openFriendSettings()}>
            {friendWords.settingsButton}
          </button>
        </div>
      {:else}
        <h2 class="settings__heading">{words.panes[pane]}</h2>
      {/if}
      <div class="settings__pane" class:settings__pane--waiting={!paneReady && !waitedOut}>
      {#if pane === "profile"}
            <!-- First in Profile, so it is the first thing Settings shows: saved in one step. -->
            <section class="settings__group" aria-labelledby="settings-name">
              {@render heading("settings-name", podWords.nameTitle, "name")}
              <form class="settings__namerow" onsubmit={(event) => void saveName(event)}>
                <input
                  class="field corner settings__name"
                  type="text"
                  spellcheck="false"
                  autocomplete="off"
                  aria-labelledby="settings-name"
                  aria-describedby="settings-name-said"
                  aria-invalid={tooLong}
                  bind:value={typed}
                  oninput={() => (nameNotice = null)}
                />
                <button
                  class="button button--line corner"
                  type="submit"
                  disabled={!nameChanged || !nameFits(typed) || savingName}
                >
                  {words.saveName}
                </button>
              </form>
              <!-- One line in a place of its own height, so nothing below moves. It says when the
                   name shows, then what became of a save, until the field is typed in. -->
              <p id="settings-name-said" class="settings__notice settings__said" class:settings__problem={tooLong || nameNotice?.problem} role="status">
                {tooLong ? podWords.nameTooLong : (nameNotice?.text ?? (podRole !== null ? words.nameShowsNow : words.nameShowsNext))}
              </p>
            </section>

            <section class="settings__group" aria-labelledby="settings-picture">
              {@render heading("settings-picture", pictureWords.title, "picture")}
              {#if podRole !== null}
                <p class="settings__notice">{words.nameShowsNow}</p>
              {/if}
              <PictureChoice
                {desk}
                {name}
                hue={storedHue()}
                onready={() => (pictureReady = true)}
                onchanged={(bytes) => {
                  onpicture?.(bytes);
                  feel("picture", felt.saved);
                }}
              />
            </section>
      {:else if pane === "player"}
            <section class="settings__group" aria-labelledby="settings-player">
              {@render heading("settings-player", playerWords.label, "player", true)}
              <div class="settings__rows" role="radiogroup" aria-labelledby="settings-player">
                {#each all as player (player)}
                  <div class="settings__row">
                    <button
                      class="choice corner"
                      type="button"
                      role="radio"
                      aria-checked={player === selected}
                      onclick={() => {
                        if (player !== selected) feel("player", felt.saved);
                        onselect(player);
                      }}
                    >
                      <span class="choice__dot" aria-hidden="true"></span>
                      <ProviderMark {player} size={22} />
                      <span class="choice__name">{playerWords.names[player]}</span>
                      <span class="choice__state">{stateOf(player)}</span>
                    </button>
                    {#if presenceOf(statuses, player) === "not_running" || wantsOpening(player)}
                      <button class="button button--line corner" type="button" onclick={() => onopen(player)}>
                        {playerWords.open(playerWords.names[player])}
                      </button>
                    {/if}
                  </div>
                {/each}
              </div>
              {#if notice !== null}
                <p class="settings__notice" role="status">{notice}</p>
              {/if}
            </section>

            {#if signIns === null || signIns.length > 0}
            <section class="settings__group" aria-labelledby="settings-accounts">
              {@render heading("settings-accounts", words.signInTitle, "accounts")}
              <p class="settings__line">{words.accountsLine}</p>
              {#if signIns !== null}
                <div class="settings__rows">
                  {#each signIns as account (account.player)}
                    {@const service = playerWords.names[account.player]}
                    <div class="settings__row settings__account">
                      <ProviderMark player={account.player} size={22} />
                      <span class="settings__service">{service}</span>
                      <span class="settings__state">{accountState(account)}</span>
                      {#if !account.available}
                        <button
                          class="button button--line corner"
                          type="button"
                          disabled
                          title={words.noSignInWhy(service)}
                        >
                          {words.signIn}
                        </button>
                      {:else if account.waiting}
                        <button
                          class="button button--line corner"
                          type="button"
                          onclick={() => void desk.cancel()}
                        >
                          {words.cancelSignIn}
                        </button>
                      {:else if account.signedIn}
                        <button
                          class="button button--line corner"
                          type="button"
                          onclick={() => void signOut(account.player)}
                        >
                          {words.signOut}
                        </button>
                      {:else}
                        <button
                          class="button button--line corner"
                          type="button"
                          onclick={() => void signIn(account.player)}
                        >
                          {words.signIn}
                        </button>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}
              {#if accountNotice !== null}
                <p class="settings__notice" role="status">{accountNotice}</p>
              {:else if signIns?.some((account) => !account.available)}
                <p class="settings__notice">
                  {words.noSignInWhy(
                    signIns
                      .filter((account) => !account.available)
                      .map((account) => playerWords.names[account.player])
                      .join(" and "),
                  )}
                </p>
              {/if}
            </section>
            {/if}

            <section class="settings__group" aria-labelledby="settings-matches">
              {@render heading("settings-matches", words.matches, "matches")}
              <div class="settings__act">
                <button
                  class="button button--line corner"
                  type="button"
                  disabled={clearing || podRole !== null}
                  aria-describedby={podRole !== null ? "settings-matches-why" : undefined}
                  onclick={() => void clear()}
                >
                  {words.clearMatches}
                </button>
                {#if cleared !== null}
                  <p class="settings__notice" role="status">{cleared}</p>
                {/if}
              </div>
              {#if podRole !== null}
                <p id="settings-matches-why" class="settings__notice">{words.matchesInPod}</p>
              {/if}
            </section>
      {:else if pane === "sky"}
            <!-- The place belongs to Follow the sun and stands under it, with its fields
                 named above them so a filled field still says what it holds. Cover light is a
                 group of its own. -->
            <section class="settings__group" aria-labelledby="settings-sun">
              {@render heading("settings-sun", words.skyLiveName, "sky", true)}
              <label class="settings__switch">
                <input
                  type="checkbox"
                  checked={skyOn}
                  onchange={(event) => {
                    skyOn = event.currentTarget.checked;
                    storeSkyLive(skyOn);
                    releaseSky();
                  }}
                />
                <span class="choice__name">{words.skyLiveName}</span>
              </label>
              {#if skyOn}
                <!-- The place belongs to the switch above it and comes with it: these fields
                     fade in, over the time of a change of state, and nothing else moves. -->
                <div class="settings__group" in:fadeIn>
                <button
                  class="button button--line corner"
                  type="button"
                  disabled={locating}
                  onclick={() => void useMyLocation()}
                >
                  {locating ? words.skyLocating : words.skyUseLocation}
                </button>
                <!-- Each number keeps its name above it: a placeholder is gone once the field
                     is filled, and the two numbers look alike. -->
                <div class="settings__place">
                  <label class="settings__coord">
                    <span class="settings__coordname">{words.skyLat}</span>
                    <input
                      class="field corner"
                      type="text"
                      inputmode="decimal"
                      spellcheck="false"
                      autocomplete="off"
                      bind:value={latField}
                      aria-invalid={placeProblem !== null}
                      aria-describedby="settings-place-line{placeProblem !== null ? ' settings-place-problem' : ''}"
                      onchange={savePlace}
                    />
                  </label>
                  <label class="settings__coord">
                    <span class="settings__coordname">{words.skyLon}</span>
                    <input
                      class="field corner"
                      type="text"
                      inputmode="decimal"
                      spellcheck="false"
                      autocomplete="off"
                      bind:value={lonField}
                      aria-invalid={placeProblem !== null}
                      aria-describedby="settings-place-line{placeProblem !== null ? ' settings-place-problem' : ''}"
                      onchange={savePlace}
                    />
                  </label>
                </div>
                <p id="settings-place-line" class="settings__notice">{words.skyPlaceLine}</p>
                <!-- What became of the place: kept, cleared, found, or why not. The line is
                     there before anything is said, so saving a place moves nothing under it. -->
                <p
                  id="settings-place-problem"
                  class="settings__notice settings__said"
                  class:settings__problem={placeProblem !== null}
                  role="status"
                >
                  {placeProblem ?? skyNotice ?? ""}
                </p>
                </div>
              {/if}
              <!-- After the sun and its place, which belong together: what a cover does to
                   the window is a choice of its own. -->
              <label class="settings__switch settings__switch--apart">
                <input
                  type="checkbox"
                  checked={coverLight.on}
                  onchange={(event) => coverLight.set(event.currentTarget.checked)}
                />
                <span class="choice__name">{words.coverLightName}</span>
              </label>
              <p class="settings__notice">{words.coverLightLine}</p>
            </section>

            <section class="settings__group" aria-labelledby="settings-cover">
              {@render heading("settings-cover", words.coverLightName, "cover", true)}
              <label class="settings__switch">
                <input
                  type="checkbox"
                  checked={coverLight.on}
                  onchange={(event) => {
                    coverLight.set(event.currentTarget.checked);
                    feel("cover", felt.saved);
                  }}
                />
                <span class="choice__name">{words.coverLightName}</span>
              </label>
              <p class="settings__notice">{words.coverLightLine}</p>
            </section>
      {:else if pane === "friends" && friendsView === "list"}
              {#if friendsUnread}
              <!-- The friend settings could not be read: said here, with the way to try again,
                   and not a level further in. Without it the pane held one button and looked
                   unfinished. -->
              <div class="settings__act">
                <p class="settings__notice settings__problem" role="status">{words.readFailed}</p>
                <button class="button button--line corner" type="button" onclick={readFriends}>{words.retry}</button>
              </div>
            {:else if friendsNow !== null && !friendsNow.on}
              <p class="settings__line">{friendWords.offInSettings}</p>
            {/if}
            {#if friendsNow?.on === true}
              <!-- The list, requests, codes and each friend's page (2.1). Keyed by the stats
                   choice, so the numbers are read again when it changes. -->
              {#key friendsNow.share_stats}
                <section class="settings__group">
                  <SettingsFriends bind:this={friendsList} desk={friendsDesk} known={friendsNow} onjoinhost={(id) => onjoinhost?.(id)} />
                </section>
              {/key}
            {/if}
      {:else if pane === "friends"}
            <section class="settings__group" aria-labelledby="settings-friends">
              {@render heading("settings-friends", friendWords.title, "friends", true)}
              <p class="settings__line">{friendWords.settingsLine}</p>
              {#if friendsUnread}
                <div class="settings__act">
                  <p class="settings__notice settings__problem" role="status">{words.readFailed}</p>
                  <button class="button button--line corner" type="button" onclick={readFriends}>{words.retry}</button>
                </div>
              {/if}
              <label class="settings__switch">
                <input
                  type="checkbox"
                  checked={friendsNow?.on ?? false}
                  disabled={friendsNow === null || friendsBusy}
                  onchange={(event) => {
                    const box = event.currentTarget;
                    void switchFriends({ on: box.checked }).then(() => settle(box, friendsNow?.on));
                  }}
                />
                <span class="choice__name">{friendWords.turnOn}</span>
              </label>
              <label class="settings__switch">
                <input
                  type="checkbox"
                  checked={friendsNow?.show_online ?? false}
                  disabled={friendsNow === null || !friendsNow.on || friendsBusy}
                  onchange={(event) => {
                    const box = event.currentTarget;
                    void switchFriends({ showOnline: box.checked }).then(() => settle(box, friendsNow?.show_online));
                  }}
                />
                <span class="choice__name">{friendWords.showOnline}</span>
              </label>
              <label class="settings__switch">
                <input
                  type="checkbox"
                  checked={friendsNow?.list_pod ?? false}
                  disabled={friendsNow === null || !friendsNow.on || friendsBusy}
                  onchange={(event) => {
                    const box = event.currentTarget;
                    void switchFriends({ listPod: box.checked }).then(() => settle(box, friendsNow?.list_pod));
                  }}
                />
                <span class="choice__name">{friendWords.listPod}</span>
              </label>
              <p class="settings__notice">{friendWords.listPodLine}</p>
              <label class="settings__switch">
                <input
                  type="checkbox"
                  checked={friendsNow?.share_stats ?? false}
                  disabled={friendsNow === null || !friendsNow.on || friendsBusy}
                  onchange={(event) => {
                    const box = event.currentTarget;
                    void switchFriends({ shareStats: box.checked }).then(() => settle(box, friendsNow?.share_stats));
                  }}
                />
                <span class="choice__name">{friendWords.shareStats}</span>
              </label>
              <p class="settings__notice">{friendWords.shareStatsLine}</p>
              {#if friendsNow?.id != null}
                <div class="settings__act">
                  <button
                    class="button button--line corner"
                    type="button"
                    disabled={friendsBusy}
                    onclick={() => (forgetAsked = true)}
                  >
                    {friendWords.forget}
                  </button>
                </div>
              {/if}
              {#if friendsNotice !== null}
                <p class="settings__notice" role="status">{friendsNotice}</p>
              {/if}
              {#if forgetAsked}
                <Question
                  title={friendWords.forgetTitle}
                  line={friendWords.forgetLine}
                  confirm={friendWords.forgetYes}
                  cancel={friendWords.forgetNo}
                  onconfirm={() => void forgetFriends()}
                  oncancel={() => (forgetAsked = false)}
                />
              {/if}
            </section>
      {:else if pane === "privacy"}
            <section class="settings__group" aria-labelledby="settings-privacy">
              {@render heading("settings-privacy", help.privacyTitle, "privacy", true)}
              <div class="settings__act">
                <button class="button button--line corner" type="button" data-opens="privacy" onclick={(event) => void openInner("privacy", event.currentTarget)}>
                  {help.privacyPolicy}
                </button>
                <button class="button button--line corner" type="button" data-opens="terms" onclick={(event) => void openInner("terms", event.currentTarget)}>
                  {help.terms}
                </button>
              </div>
              {#if usageUnread}
                <div class="settings__act">
                  <p class="settings__notice settings__problem" role="status">{help.usage}: {words.readFailed}</p>
                  <button class="button button--line corner" type="button" onclick={readUsage}>{words.retry}</button>
                </div>
              {/if}
              <label class="settings__switch" class:settings__gone={usageUnread}>
                <input
                  type="checkbox"
                  checked={usage?.enabled ?? false}
                  disabled={usage === null}
                  onchange={(event) => {
                    const box = event.currentTarget;
                    void switchUsage(box.checked).then(() => settle(box, usage?.enabled));
                  }}
                />
                <span class="choice__name">{help.usage}</span>
              </label>
              {#if usageError !== null}
                <!-- A save that failed says so: the box alone going back would look like a dead control. -->
                <p class="settings__notice" role="status">{usageError}</p>
              {/if}
              <p class="settings__notice">{help.usageLine}</p>
              {#if usage !== null}
                <details class="settings__details">
                  <summary>{help.usageSeeWhat}</summary>
                  {#if !usage.enabled}
                    <p class="settings__notice">{help.usageOff}</p>
                  {:else if usage.preview.pods.length === 0 && usage.preview.searches === 0 && usage.preview.links_pasted === 0 && usage.preview.compact_player === 0 && usage.preview.crashes === 0}
                    <p class="settings__notice">{help.usageNothing}</p>
                  {:else}
                    <pre class="settings__licenses">{JSON.stringify(usage.preview, null, 2)}</pre>
                  {/if}
                </details>
              {/if}
              <label class="settings__switch">
                <input
                  type="checkbox"
                  checked={discordPresence.on}
                  disabled={discord !== null && !discord.available}
                  aria-describedby="settings-discord-line"
                  onchange={(event) => {
                    const box = event.currentTarget;
                    discordNotice = null;
                    try {
                      discordPresence.set(box.checked);
                      feel("privacy", felt.saved);
                    } catch (error) {
                      box.checked = discordPresence.on;
                      discordNotice = words.notSaved(why(error));
                    }
                    readDiscord();
                  }}
                />
                <span class="choice__name">{words.discordName}</span>
              </label>
              {#if discordNotice !== null}
                <p class="settings__notice settings__problem" role="status">{discordNotice}</p>
              {/if}
              <p id="settings-discord-line" class="settings__notice">{words.discordLine}</p>
              {#if discord !== null && !discord.available}
                <p class="settings__notice">{words.discordUnavailable}</p>
              {:else if discordPresence.on && discord !== null}
                <p class="settings__notice" role="status">
                  {#if discord.shown}
                    {words.discordShown}
                  {:else if discord.connection_failed}
                    {words.discordConnectionFailed}
                  {:else if discord.retrying}
                    {words.discordRetrying}
                  {:else}
                    {words.discordWaiting}
                  {/if}
                </p>
              {/if}
            </section>
      {:else if pane === "updates"}
            <section class="settings__group" aria-labelledby="settings-updates">
              {@render heading("settings-updates", words.panes.updates, "updates", true)}
              {#if update.step === "found" || update.step === "installing"}
                <p class="settings__notice" role="status">{words.updateFound(update.version)}</p>
                <button
                  class="button button--line corner"
                  type="button"
                  disabled={update.step === "installing" || !update.installable}
                  onclick={() =>
                    update.step === "found" && void installUpdate(update.version, update.installable)}
                >
                  {update.step === "installing"
                    ? words.installingUpdate(update.version)
                    : words.installUpdate(update.version)}
                </button>
                {#if update.step === "installing"}
                  <div class="settings__progress">
                    <progress
                      class="settings__bar"
                      aria-label={words.updateProgress}
                      max="100"
                      value={progress?.step === "downloading" ? percent : progress === null ? 0 : 100}
                    ></progress>
                    <p class="settings__notice" role="status">
                      {words.updateStep[progress?.step ?? "downloading"]}
                      {#if progress !== null && progress.step === "downloading"}
                        {percent === null ? "" : `${percent}% `}{words.updateBytes(progress.received, progress.total)}
                      {/if}
                    </p>
                  </div>
                {/if}
                <p class="settings__notice">
                  {update.step === "found" && !update.installable
                    ? words.updateNotInDebug
                    : words.installUpdateLine}
                </p>
              {:else}
                <button
                  class="button button--line corner"
                  type="button"
                  disabled={update.step === "checking"}
                  onclick={() => void checkUpdates()}
                >
                  {update.step === "checking" ? words.checkingUpdates : words.checkUpdates}
                </button>
                {#if update.step === "newest"}
                  <p class="settings__notice" role="status">{words.upToDate}</p>
                {/if}
              {/if}
              {#if endPodFor !== null}
                  <Question
                    title={words.updateEndsPodTitle}
                    line={podRole === "guest" ? words.updateLeavesPod : words.updateEndsPod}
                    confirm={podRole === "guest" ? words.updateLeavesPodYes : words.updateEndsPodYes}
                    cancel={words.updateEndsPodNo}
                    onconfirm={() => {
                      const wanted = endPodFor;
                      endPodFor = null;
                      if (wanted !== null) void installUpdate(wanted.version, wanted.installable, true);
                    }}
                    oncancel={() => (endPodFor = null)}
                  />
                {/if}
                {#if updateNotice !== null}
                <p class="settings__notice" role="status">{updateNotice}</p>
              {/if}
              <label class="settings__switch">
                <input
                  type="checkbox"
                  checked={autoChecks}
                  onchange={(event) => {
                    const box = event.currentTarget;
                    autoChecksNotice = null;
                    try {
                      storeUpdateChecks(box.checked);
                      autoChecks = box.checked;
                      feel("updates", felt.saved);
                    } catch (error) {
                      box.checked = autoChecks;
                      autoChecksNotice = words.notSaved(why(error));
                    }
                  }}
                />
                <span class="choice__name">{words.autoChecks}</span>
              </label>
              {#if autoChecksNotice !== null}
                <p class="settings__notice settings__problem" role="status">{autoChecksNotice}</p>
              {/if}
              <p class="settings__notice">{words.autoChecksLine}</p>
              {#if shortcut !== null}
                <label class="settings__switch settings__switch--apart">
                  <input
                    type="checkbox"
                    checked={shortcut}
                    disabled={shortcutBusy}
                    onchange={(event) => void changeShortcut(event.currentTarget)}
                  />
                  <span class="choice__name">{words.desktopShortcut}</span>
                </label>
              {/if}
              {#if shortcutNotice !== null}
                <p class="settings__notice settings__problem" role="status">{shortcutNotice}</p>
              {/if}
            </section>
      {:else if pane === "help"}
            <section class="settings__group" aria-labelledby="settings-help">
              {@render heading("settings-help", help.helpTitle, "help")}
              <p class="settings__line">
                {help.supportLine}
                <span class="settings__address" bind:this={address}>{SUPPORT_EMAIL}</span>
              </p>
              <div class="settings__act">
                <button class="button button--line corner" type="button" onclick={() => void copyEmail()}>
                  {help.copyEmail}
                </button>
                {#if copied !== "idle"}
                  <p class="settings__notice" role="status">
                    {copied === "copied" ? help.emailCopied : help.emailNotCopied}
                  </p>
                {/if}
              </div>
              <div class="settings__act">
                <button class="button button--line corner" type="button" onclick={onlogs}>{help.sendLogs}</button>
                <button
                  class="button button--quiet corner"
                  type="button"
                  disabled={podRole !== null}
                  aria-describedby={podRole !== null ? "settings-intro-why" : undefined}
                  onclick={onintro}
                >
                  {help.showIntro}
                </button>
              </div>
              {#if podRole !== null}
                <p id="settings-intro-why" class="settings__notice">{words.introInPod}</p>
              {/if}
            </section>

            <section class="settings__group" aria-labelledby="settings-about">
              {@render heading("settings-about", words.about, "about")}
              {#if info !== null}
                <dl class="settings__facts">
                  <dt>{words.version}</dt>
                  <dd>{words.versionOf(info.version, info.debug_build)}</dd>
                  <dt>{words.runtime}</dt>
                  <dd>{info.webview ?? words.runtimeUnknown}</dd>
                  <dt>{words.protocol}</dt>
                  <dd>{words.protocolOf(info.protocol, info.protocol_minor)}</dd>
                  <dt>{words.license}</dt>
                  <dd>{words.licenseOf}</dd>
                </dl>
              {:else if infoNotice !== null}
                <p class="settings__notice" role="status">{infoNotice}</p>
              {/if}
              {#if info === null}
                <dl class="settings__facts">
                  <dt>{words.license}</dt>
                  <dd>{words.licenseOf}</dd>
                </dl>
              {/if}
              <button class="button button--line corner" type="button" data-opens="licenses" onclick={(event) => void showLicenses(event.currentTarget)}>
                {words.showLicenses}
              </button>
              {#if licenseNotice !== null}
                <p class="settings__notice" role="status">{licenseNotice}</p>
              {/if}
              <p class="settings__copyright">{brand.copyright}</p>
            </section>
      {/if}
      </div>
    {/if}
    </div>
    {/key}
    </div>
    </div>
  </div>
</div>

<style>
  /* A fixed list on the left and one pane beside it. Only the pane scrolls, so Back and every
     category stay in view however long a category is. */
  .settings {
    height: 100%;
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
  }

  .settings__side {
    display: grid;
    align-content: start;
    gap: var(--s4);
    padding: var(--s6) var(--s3) var(--s4) var(--s6);
    border-right: 1px solid var(--rule-soft);
    overflow: hidden;
  }

  .settings__top {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-left: calc(-1 * var(--s2));
  }

  .settings__back {
    width: 32px;
    padding: 0;
  }

  .settings__title {
    font: var(--text-heading);
  }

  .settings__list {
    position: relative;
    display: grid;
    gap: 2px;
  }

  /* Rows are 36 px with 2 px between them: the block moves 38 px a row, on the shared move
     time and curve. */
  .settings__glide {
    --r: var(--r-row);
    position: absolute;
    inset: 0 0 auto;
    height: 36px;
    background: var(--wash-strong);
    /* The ground leads the eye and arrives on the enter curve; the page changes at once. A
       transition starts again from where the ground is, so a reversal never jumps. */
    transition: translate var(--t-move) var(--ease-enter);
    pointer-events: none;
  }

  .settings__pages {
    display: grid;
  }

  .settings__page {
    grid-area: 1 / 1;
    display: grid;
    align-content: start;
    gap: var(--s6);
  }

  /* What a tab holds under its heading. Until its readings are in it takes its place and is
     not seen; it then comes in as one, over the time of a change of state. */
  .settings__pane {
    display: grid;
    align-content: start;
    gap: var(--s6);
    min-width: 0;
    transition: opacity var(--t-state) linear;
  }

  .settings__pane--waiting {
    visibility: hidden;
    opacity: 0;
    transition: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .settings__pane {
      transition: none;
    }
  }

  /* A category: one row of plain words. The chosen one lies in a ground of its own. */
  .settings__tab {
    --r: var(--r-row);
    height: 36px;
    padding: 0 var(--s3);
    border: 0;
    background: none;
    color: var(--fg-soft);
    font: var(--text-body);
    text-align: left;
    white-space: nowrap;
    transition: background-color var(--t-press) var(--ease);
  }

  .settings__tab:hover {
    background: var(--wash);
    color: var(--fg);
  }

  .settings__tab {
    position: relative;
  }

  .settings__tab[aria-selected="true"] {
    color: var(--fg);
    font: var(--text-strong);
  }

  .settings__tab:focus-visible {
    outline-offset: -2px;
  }

  .settings__pane {
    height: 100%;
    overflow-y: auto;
    min-width: 0;
  }

  .settings__column {
    width: min(560px, 100% - 2 * var(--s8));
    margin-left: var(--s8);
    padding: var(--s6) 0 var(--s8);
    display: grid;
    align-content: start;
    gap: var(--s6);
  }

  /* The category's name, in the place the old page's title had. */
  .settings__heading {
    font: var(--text-heading);
    min-height: 32px;
    display: flex;
    align-items: center;
  }

  /* The heading of a page inside a category takes the focus when the page opens, so the
     keyboard starts there. It is a place to start from and not a control: no ring. */
  .settings__heading:focus {
    outline: none;
  }
  /* Friends: the category's name with the list's two buttons at the right of its row. */
  .settings__titlerow {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .settings__titlerow > .settings__heading {
    margin-right: auto;
  }

  /* The one line under the name field keeps its height whatever it says. */
  .settings__said {
    min-height: 32px;
  }

  /* The 1:3 rhythm: 8 px inside a group, 24 px between groups and between the settings of
     one group. The page's gap gives the 24 px; a second switch in a group adds 16 to the 8. */
  .settings__group > .settings__switch:not(:nth-child(-n + 2)) {
    margin-top: var(--s4);
  }

  /* A long text in the pane: Back to the category, then its name. */
  .settings__inner {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-left: calc(-1 * var(--s2));
  }

  .settings__problem {
    color: var(--fg);
  }

  .settings__switch.settings__gone {
    display: none;
  }

  /* A group named only for a screen reader takes no room until it has a change to confirm. */
  .settings__head.settings__head--quiet {
    position: relative;
    min-height: 0;
    height: 0;
    overflow: visible;
  }

  /* Its "Saved" stands at the right end of the category's title row above, where nothing else
     is, and never on the group's first line. */
  .settings__head--quiet > :global(.confirm) {
    position: absolute;
    right: 0;
    bottom: calc(100% + var(--s2));
  }

  .settings__group:has(> .settings__head--quiet) {
    margin-top: calc(-1 * var(--s2));
  }

  .settings__group {
    display: grid;
    gap: var(--s2);
  }

  /* A button is as wide as its words, wherever it stands. */
  .settings__group > :global(.button) {
    justify-self: start;
  }

  .settings__unseen {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  /* A section's name, and beside it the moment its last change was felt. */
  .settings__head {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-height: 24px;
  }

  .settings__label {
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg-soft);
  }

  .settings__namerow {
    display: flex;
    gap: var(--s2);
    align-items: center;
  }

  .settings__name {
    flex: 0 1 320px;
    min-width: 0;
  }

  .settings__rows {
    border-top: 1px solid var(--rule-soft);
  }

  .settings__row {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-height: 52px;
    border-bottom: 1px solid var(--rule-soft);
  }

  .choice {
    --r: var(--r-row);
    flex: 1;
    display: flex;
    align-items: center;
    gap: var(--s3);
    height: 40px;
    margin-left: calc(-1 * var(--s2));
    padding: 0 var(--s2);
    border: 0;
    background: none;
    text-align: left;
  }

  .choice:hover {
    background: var(--wash);
  }

  .choice__dot {
    width: 16px;
    height: 16px;
    border: 1.5px solid var(--fg-soft);
    border-radius: 50%;
  }

  .choice[aria-checked="true"] .choice__dot {
    border: 5px solid var(--fg);
  }

  .choice__name {
    font: var(--text-strong);
  }

  .choice__state {
    margin-left: auto;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .settings__facts {
    display: grid;
    grid-template-columns: 120px 1fr;
    border-top: 1px solid var(--rule-soft);
    user-select: text;
    -webkit-user-select: text;
  }

  .settings__facts dt,
  .settings__facts dd {
    padding: 10px 0;
    border-bottom: 1px solid var(--rule-soft);
  }

  .settings__facts dt {
    color: var(--fg-soft);
  }

  .settings__facts dd {
    font-variant-numeric: tabular-nums;
  }

  .settings__line {
    max-width: 52ch;
    color: var(--fg-soft);
  }

  .settings__account {
    gap: var(--s3);
    padding-left: var(--s2);
  }

  .settings__service {
    font: var(--text-strong);
  }

  .settings__state {
    margin-left: auto;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .settings__act {
    display: flex;
    align-items: center;
    gap: var(--s4);
  }

  .settings__notice,
  .settings__copyright {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .settings__notice,
  .settings__address {
    user-select: text;
    -webkit-user-select: text;
  }

  .settings__copyright {
    margin-top: var(--s2);
  }

  .settings__progress {
    display: grid;
    gap: var(--s1);
    max-width: 360px;
  }

  /* The download, filled in the strongest text color on a quiet track. */
  .settings__bar {
    appearance: none;
    width: 100%;
    height: 4px;
    border: 0;
    border-radius: 2px;
    background: var(--rule-soft);
    overflow: hidden;
  }

  .settings__bar::-webkit-progress-bar {
    background: var(--rule-soft);
  }

  .settings__bar::-webkit-progress-value {
    background: var(--fg);
    transition: width var(--t-move) var(--ease);
  }

  .settings__switch {
    display: flex;
    align-items: center;
    gap: var(--s3);
  }

  /* One line kept for what a save came to. */
  .settings__said {
    min-height: 1lh;
  }

  .settings__place {
    display: flex;
    gap: var(--s2);
  }

  .settings__coord {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s1);
  }

  .settings__coordname {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .settings__coord .field {
    min-width: 0;
  }

  /* A choice that does not belong to the one above it stands a group's distance away. */
  .settings__switch--apart {
    margin-top: var(--s5);
  }

  .settings__details summary {
    cursor: pointer;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  /* The license file is plain text set for 80 columns. */
  .settings__licenses {
    font: var(--text-meta);
    font-family: var(--font-mono);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--fg-soft);
    user-select: text;
    -webkit-user-select: text;
  }

  @media (prefers-reduced-motion: reduce) {
    .settings__glide,
    .settings__tab,
    .settings__bar::-webkit-progress-value {
      transition: none;
    }
  }
</style>
