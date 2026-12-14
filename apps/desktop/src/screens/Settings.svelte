<!-- <wtl> project: orca | file: apps/desktop/src/screens/Settings.svelte | author: watchthelight </wtl> -->
<!-- Settings. It holds what this build can really change, which is the name the other person
     sees and the music player, and what it can report about itself. A setting appears here
     when it works. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { signInFailure, type Account, type AccountDesk } from "../lib/accounts";
  import type { BuildFacts } from "../lib/info";
  import { onUpdateProgress, type UpdateProgress } from "../lib/events";
  import type { UpdateState } from "../lib/shell";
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
  import { friendsForget, friendsSet, friendsState } from "../lib/shell";
  import type { FriendsState } from "../lib/friends";
  import { friends as friendWords } from "../strings/friends";
  import { intro } from "../strings/intro";
  import { help, SUPPORT_EMAIL } from "../strings/help";
  import Doc from "../ui/Doc.svelte";
  import PictureChoice from "../ui/PictureChoice.svelte";
  import { storedHue } from "../lib/profile";
  import { picture as pictureWords } from "../strings/picture";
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
  }: {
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
    onname: (name: string) => void;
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

  /** A policy while it is shown in place of the settings. */
  let legal = $state<"privacy" | "terms" | null>(null);
  let usage = $state<UsageState | null>(null);
  let usageError = $state<string | null>(null);
  let copied = $state<Copied>("idle");
  let address = $state<HTMLElement | null>(null);

  $effect(() => {
    usageState().then(
      (found) => (usage = found),
      () => (usage = null),
    );
  });

  let friendsNow = $state<FriendsState | null>(null);
  let friendsBusy = $state(false);
  let friendsNotice = $state<string | null>(null);
  let forgetAsked = $state(false);

  $effect(() => {
    friendsState().then(
      (found) => (friendsNow = found),
      () => (friendsNow = null),
    );
  });

  /** Saves one change to the friends choices and tells the report service. */
  async function switchFriends(change: Partial<{ on: boolean; showOnline: boolean; listPod: boolean }>): Promise<void> {
    if (friendsNow === null) return;
    friendsBusy = true;
    friendsNotice = null;
    try {
      friendsNow = await friendsSet({
        on: change.on ?? friendsNow.on,
        showOnline: change.showOnline ?? friendsNow.show_online,
        listPod: change.listPod ?? friendsNow.list_pod,
        name,
        hue: storedHue(),
      });
      feel("friends", felt.saved);
    } catch (error) {
      friendsNotice = friendWords.failed(why(error));
      friendsNow = await friendsState().catch(() => null);
    }
    friendsBusy = false;
  }

  async function forgetFriends(): Promise<void> {
    forgetAsked = false;
    friendsBusy = true;
    friendsNotice = null;
    try {
      await friendsForget();
      friendsNotice = friendWords.forgotten;
    } catch (error) {
      friendsNotice = friendWords.failed(why(error));
    }
    friendsNow = await friendsState().catch(() => null);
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
  // Opened from the update button in the title bar: show the install at once.
  $effect(() => {
    if (untrack(() => updates.found?.latest != null)) {
      document.getElementById("settings-about")?.scrollIntoView({ block: "start" });
    }
  });

  /** Whether Orca looks for a new version by itself (lib/profile.ts). */
  let autoChecks = $state(updateChecks());

  const startPlace = skyPlace();
  let skyOn = $state(skyLive());
  let latField = $state(startPlace === null ? "" : String(startPlace.lat));
  let lonField = $state(startPlace === null ? "" : String(startPlace.lon));
  let skyNotice = $state<string | null>(null);
  let locating = $state(false);

  function savePlace(): void {
    const lat = Number.parseFloat(latField);
    const lon = Number.parseFloat(lonField);
    if (!Number.isFinite(lat) || !Number.isFinite(lon)) {
      clearSkyPlace();
    } else {
      storeSkyPlace(lat, lon);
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
  let frame = $state<HTMLElement | null>(null);

  // The texts start at their first line, wherever the settings were scrolled to.
  $effect(() => {
    if (licenses !== null || legal !== null) frame?.scrollTo(0, 0);
  });

  async function showLicenses(): Promise<void> {
    licenseNotice = null;
    try {
      licenses = await onlicenses();
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      licenseNotice = reason === "missing" ? words.licensesMissing : words.licensesFailed(reason);
    }
  }

  let accounts = $state<Account[] | null>(null);
  /** What the last sign-in or sign-out came to, when it failed. */
  let accountNotice = $state<string | null>(null);

  async function readAccounts(): Promise<void> {
    try {
      accounts = await desk.list();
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

  /** A name is saved as it is typed; it is confirmed once the typing rests. */
  const NAME_REST_MS = 700;
  let nameRest: ReturnType<typeof setTimeout> | undefined;
  function named(): void {
    if (!nameFits(typed)) return;
    onname(typed.trim());
    clearTimeout(nameRest);
    nameRest = setTimeout(() => feel("name", felt.saved), NAME_REST_MS);
  }

  function stateOf(player: Player): string {
    const presence = presenceOf(statuses, player);
    return presence === null ? "" : playerWords.presence[presence];
  }
</script>

{#snippet heading(id: string, text: string, at: string)}
  <div class="settings__head">
    <h2 {id} class="settings__label">{text}</h2>
    <Confirm said={success.at === at ? success.said : null} stamp={success.stamp} />
  </div>
{/snippet}

<div class="settings" bind:this={frame}>
  {#if licenses !== null}
    <div class="settings__column settings__column--wide">
      <header class="settings__head">
        <button
          class="button button--quiet corner settings__back"
          type="button"
          aria-label={words.back}
          onclick={() => (licenses = null)}
        >
          <Icon name="arrow-left" />
        </button>
        <h1 class="settings__title">{words.licenses}</h1>
      </header>
      <pre class="settings__licenses">{licenses}</pre>
    </div>
  {:else if legal !== null}
    <div class="settings__column settings__column--wide">
      <header class="settings__head">
        <button
          class="button button--quiet corner settings__back"
          type="button"
          aria-label={words.back}
          onclick={() => (legal = null)}
        >
          <Icon name="arrow-left" />
        </button>
        <span class="settings__title">{legal === "privacy" ? help.privacyPolicy : help.terms}</span>
      </header>
      <Doc source={legal === "privacy" ? privacyText : termsText} />
    </div>
  {:else}
  <div class="settings__column">
    <header class="settings__head">
      <button class="button button--quiet corner settings__back" type="button" aria-label={words.back} onclick={onback}>
        <Icon name="arrow-left" />
      </button>
      <h1 class="settings__title">{words.title}</h1>
    </header>

    <section class="settings__group" aria-labelledby="settings-name">
      {@render heading("settings-name", podWords.nameTitle, "name")}
      <input
        class="field corner settings__name"
        type="text"
        spellcheck="false"
        autocomplete="off"
        aria-labelledby="settings-name"
        aria-describedby="settings-name-hint"
        bind:value={typed}
        oninput={named}
      />
      <p id="settings-name-hint" class="settings__notice">
        {tooLong ? podWords.nameTooLong : podWords.nameHint}
      </p>
    </section>

    <section class="settings__group" aria-labelledby="settings-picture">
      {@render heading("settings-picture", pictureWords.title, "picture")}
      <p class="settings__line">{pictureWords.line}</p>
      <PictureChoice
        {desk}
        {name}
        hue={storedHue()}
        onchanged={(bytes) => {
          onpicture?.(bytes);
          feel("picture", felt.saved);
        }}
      />
    </section>

    <section class="settings__group" aria-labelledby="settings-player">
      {@render heading("settings-player", playerWords.label, "player")}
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

    <section class="settings__group" aria-labelledby="settings-sky">
      {@render heading("settings-sky", words.skyTitle, "sky")}
      <label class="settings__switch">
        <input
          type="checkbox"
          checked={skyOn}
          onchange={(event) => {
            skyOn = event.currentTarget.checked;
            storeSkyLive(skyOn);
            // The switch is answered by the sky at once: a time held on the dial in the title
            // bar would hide it, so the switch lets that go.
            releaseSky();
          }}
        />
        <span class="choice__name">{words.skyLiveName}</span>
      </label>
      <p class="settings__notice">{words.skyLiveLine}</p>
      <label class="settings__switch">
        <input
          type="checkbox"
          checked={coverLight.on}
          onchange={(event) => coverLight.set(event.currentTarget.checked)}
        />
        <span class="choice__name">{words.coverLightName}</span>
      </label>
      <p class="settings__notice">{words.coverLightLine}</p>
      {#if skyOn}
        <button
          class="button button--line corner"
          type="button"
          disabled={locating}
          onclick={() => void useMyLocation()}
        >
          {locating ? words.skyLocating : words.skyUseLocation}
        </button>
        <div class="settings__place">
          <input
            class="field corner"
            type="text"
            inputmode="decimal"
            spellcheck="false"
            autocomplete="off"
            aria-label={words.skyLat}
            placeholder={words.skyLat}
            bind:value={latField}
            onchange={savePlace}
          />
          <input
            class="field corner"
            type="text"
            inputmode="decimal"
            spellcheck="false"
            autocomplete="off"
            aria-label={words.skyLon}
            placeholder={words.skyLon}
            bind:value={lonField}
            onchange={savePlace}
          />
        </div>
        <p class="settings__notice">{words.skyPlaceLine}</p>
        {#if skyNotice !== null}
          <p class="settings__notice" role="status">{skyNotice}</p>
        {/if}
      {/if}
    </section>

    {#if signIns === null || signIns.length > 0}
    <section class="settings__group" aria-labelledby="settings-accounts">
      {@render heading("settings-accounts", words.accounts, "accounts")}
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
      <p class="settings__line">{words.matchesLine}</p>
      <div class="settings__act">
        <button
          class="button button--line corner"
          type="button"
          disabled={clearing}
          onclick={() => void clear()}
        >
          {words.clearMatches}
        </button>
        {#if cleared !== null}
          <p class="settings__notice" role="status">{cleared}</p>
        {/if}
      </div>
    </section>

    <section class="settings__group" aria-labelledby="settings-friends">
      {@render heading("settings-friends", friendWords.title, "friends")}
      <p class="settings__line">{friendWords.settingsLine}</p>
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

    <section class="settings__group" aria-labelledby="settings-privacy">      {@render heading("settings-privacy", help.privacyTitle, "privacy")}
      <div class="settings__act">
        <button class="button button--line corner" type="button" onclick={() => (legal = "privacy")}>
          {help.privacyPolicy}
        </button>
        <button class="button button--line corner" type="button" onclick={() => (legal = "terms")}>
          {help.terms}
        </button>
      </div>
      <label class="settings__switch">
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
    </section>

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
      <p class="settings__line">{help.sendLogsLine}</p>
      <div class="settings__act">
        <button class="button button--line corner" type="button" onclick={onlogs}>{help.sendLogs}</button>
        <button class="button button--quiet corner" type="button" onclick={onintro}>{help.showIntro}</button>
      </div>
    </section>

    <section class="settings__group" aria-labelledby="settings-about">      {@render heading("settings-about", words.about, "about")}
      {#if info !== null}
        <dl class="settings__facts">
          <dt>{words.version}</dt>
          <dd>{words.versionOf(info.version, info.debug_build)}</dd>
          <dt>{words.runtime}</dt>
          <dd>{info.webview ?? words.runtimeUnknown}</dd>
          <dt>{words.protocol}</dt>
          <dd>{words.protocolOf(info.protocol, info.protocol_minor)}</dd>
        </dl>
      {:else if infoNotice !== null}
        <p class="settings__notice" role="status">{infoNotice}</p>
      {/if}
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
            autoChecks = event.currentTarget.checked;
            storeUpdateChecks(autoChecks);
            feel("about", felt.saved);
          }}
        />
        <span class="choice__name">{words.autoChecks}</span>
      </label>
      <p class="settings__notice">{words.autoChecksLine}</p>
      <dl class="settings__facts">
        <dt>{words.license}</dt>
        <dd>{words.licenseOf}</dd>
      </dl>
      <button class="button button--line corner" type="button" onclick={() => void showLicenses()}>
        {words.showLicenses}
      </button>
      {#if licenseNotice !== null}
        <p class="settings__notice" role="status">{licenseNotice}</p>
      {/if}
      <p class="settings__copyright">{brand.copyright}</p>
    </section>
  </div>
  {/if}
</div>

<style>
  /* The whole width scrolls, so the back control can hang in the margin beside the column
     without being cut off. */
  .settings {
    height: 100%;
    overflow-y: auto;
  }

  .settings__column {
    width: min(560px, 100% - 2 * var(--s12));
    margin: 0 auto;
    padding: var(--s6) 0 var(--s8);
    display: grid;
    align-content: start;
    gap: var(--s8);
  }

  .settings__head {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-left: calc(-1 * (32px + var(--s2)));
  }

  .settings__back {
    width: 32px;
    padding: 0;
  }

  .settings__title {
    font: var(--text-heading);
  }

  .settings__group {
    display: grid;
    gap: var(--s2);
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

  .settings__name {
    max-width: 320px;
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
    margin-top: var(--s2);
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
    margin-top: var(--s3);
  }

  .settings__place {
    display: flex;
    gap: var(--s2);
    margin-top: var(--s2);
  }

  .settings__place .field {
    flex: 1;
    min-width: 0;
  }

  .settings__details summary {
    cursor: pointer;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .settings__column--wide {
    width: min(760px, 100% - 2 * var(--s12));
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
    .settings__bar::-webkit-progress-value {
      transition: none;
    }
  }
</style>
