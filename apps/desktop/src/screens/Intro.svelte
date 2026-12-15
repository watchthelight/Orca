<!-- <wtl> project: orca | file: apps/desktop/src/screens/Intro.svelte | author: watchthelight </wtl> -->
<!-- The intro: who made Orca, what it does, the picture the listener may use, the sky that can
     follow the sun where they are, and what Orca does with their data. Shown once to everyone who has not seen this version's intro, and again
     from Settings. Every step can be skipped, and nothing here is sent anywhere: the usage
     switch only takes effect from now on, and only when it is turned on. -->
<script lang="ts">
  import madeBy from "../assets/made-by.webp";
  import privacyText from "../../../../docs/legal/privacy.md?raw";
  import termsText from "../../../../docs/legal/terms.md?raw";
  import type { Snippet } from "svelte";
  import { onMount } from "svelte";
  import { introSteps } from "../lib/intro";
  import { refreshLiveSky } from "../lib/livesky";
  import { skyLive, skyPlace, storeSkyLive, storeSkyPlace } from "../lib/profile";
  import { discordAccount, discordState, friendsSet, friendsState, openPage, reason, skyLocate, usageSet, usageState } from "../lib/shell";
  import { storedHue, storedName } from "../lib/profile";
  import type { FriendsState } from "../lib/friends";
  import { friends as friendWords } from "../strings/friends";
  import { settings as settingsWords } from "../strings/settings";
  import { intro as words } from "../strings/intro";
  import { arrive, pageOut } from "../lib/pages";
  import Doc from "../ui/Doc.svelte";
  import Icon from "../ui/Icon.svelte";
  import Confirm from "../ui/Confirm.svelte";
  import { confirm as felt } from "../strings/confirm";
  import { discordPresence } from "../lib/discord.svelte";

  let {
    pages = "all",
    picture = undefined,
    discordPicture = undefined,
    ondone,
  }: {
    /** All of the intro, or only the pages that are new to somebody who saw an earlier one. */
    pages?: "all" | "new";
    /** The step about the listener's picture, when this build can offer one. */
    picture?: Snippet | undefined;
    /** The Discord picture page's chooser (ui/PictureChoice.svelte with only="discord"). */
    discordPicture?: Snippet | undefined;
    ondone: () => void;
  } = $props();

  /** Whether this copy can connect Discord; the page is left out when it cannot. */
  let canDiscord = $state(false);
  onMount(() => {
    discordAccount().then(
      (found) => (canDiscord = found.available),
      () => (canDiscord = false),
    );
  });
  const steps = $derived(introSteps(pages, picture !== undefined, canDiscord && discordPicture !== undefined));
  let at = $state(0);
  const step = $derived(steps[Math.min(at, steps.length - 1)] ?? "welcome");
  /** The saved choice, read when the intro opens. Null until it is known. */
  let usage = $state<boolean | null>(null);
  let usageError = $state<string | null>(null);
  let reading = $state<"privacy" | "terms" | null>(null);
  /** The way the listener is going: 1 forward, -1 back. Pages leave and arrive along it. */
  let way = $state(1);
  /** What fills the page now. A change of it takes one page out and brings the next in. */
  const showing = $derived(reading === null ? step : `read-${reading}`);

  function go(by: number): void {
    way = by;
    at += by;
  }

  function read(which: "privacy" | "terms" | null): void {
    way = which === null ? -1 : 1;
    reading = which;
  }

  /** Lets the parts of a page that arrives land one after the other. */
  function land(node: HTMLElement): void {
    arrive(node, way);
  }

  onMount(() => {
    usageState().then(
      (found) => (usage = found.enabled),
      (error) => (usageError = words.usageNotRead(reason(error))),
    );
  });

  /** Saves the choice at once, on or off, so Skip and Start keep what the box shows. */
  async function chooseUsage(on: boolean): Promise<void> {
    const before = usage;
    usage = on;
    usageError = null;
    try {
      await usageSet(on);
      feel("usage");
    } catch (error) {
      usage = before;
      usageError = words.usageNotSaved(reason(error));
    }
  }

  /** Whether the sky follows the sun with a place to put it, as the page shows it. */
  let skyOn = $state(skyLive() && skyPlace() !== null);
  let locating = $state(false);
  let skyNotice = $state<string | null>(null);

  /**
   * Asks Windows where this computer is, on the listener's press and not before. With a place,
   * the sky is turned on. Without one nothing changes, and the line says why.
   */
  async function useLocation(): Promise<void> {
    locating = true;
    skyNotice = null;
    try {
      const [lat, lon] = await skyLocate();
      storeSkyPlace(lat, lon);
      storeSkyLive(true);
      skyOn = true;
      refreshLiveSky();
    } catch (error) {
      skyNotice = words.skyFailed(reason(error));
    }
    locating = false;
  }

  /** Takes the yes back. The place stays kept, as in Settings, where it can be cleared. */
  function skyOff(): void {
    storeSkyLive(false);
    skyOn = false;
    skyNotice = null;
    refreshLiveSky();
  }

  /** The friends choice as kept; null until read. A choice made before (in 1.9, or in Settings)
   * shows as made, and Skip keeps it. */
  let friendsNow = $state<FriendsState | null>(null);
  let friendsBusy = $state(false);
  let friendsNotice = $state<string | null>(null);

  onMount(() => {
    friendsState().then(
      (found) => (friendsNow = found),
      () => (friendsNotice = words.friendsUnread),
    );
  });

  /** The same saved value as the "Use friends" switch in Settings, set the same way. */
  async function chooseFriends(on: boolean): Promise<void> {
    friendsBusy = true;
    friendsNotice = null;
    try {
      friendsNow = await friendsSet({
        on,
        showOnline: friendsNow?.show_online ?? false,
        listPod: friendsNow?.list_pod ?? false,
        name: storedName(),
        hue: storedHue(),
      });
      feel("friends");
    } catch (error) {
      friendsNotice = friendWords.failed(reason(error));
      friendsNow = await friendsState().catch(() => friendsNow);
    }
    friendsBusy = false;
  }

  /** The last choice saved on this page, felt beside it as in Settings (ui/Confirm.svelte). */
  let success = $state<{ at: string; stamp: number }>({ at: "", stamp: 0 });
  function feel(at: string): void {
    success = { at, stamp: success.stamp + 1 };
  }

  let discordNotice = $state<string | null>(null);
  /** Whether this copy can show itself in Discord at all; null until known. */
  let discordAvailable = $state<boolean | null>(null);
  onMount(() => {
    discordState().then(
      (found) => (discordAvailable = found.available),
      () => (discordAvailable = null),
    );
  });
  /** The same saved value as the Discord switch in Settings. */
  function chooseDiscord(box: HTMLInputElement): void {
    discordNotice = null;
    try {
      discordPresence.set(box.checked);
      feel("discord");
    } catch (error) {
      box.checked = discordPresence.on;
      discordNotice = settingsWords.notSaved(reason(error));
    }
  }

  function finish(): void {
    ondone();
  }
</script>

<div class="intro" aria-label={words.label}>
  <div class="intro__stage">
    {#key showing}
      {#if reading !== null}
        <div class="intro__reading" out:pageOut={{ way }} use:land>
          <button class="button button--quiet corner intro__back" type="button" aria-label={words.back} onclick={() => read(null)}>
            <Icon name="arrow-left" />
          </button>
          <Doc source={reading === "privacy" ? privacyText : termsText} />
        </div>
      {:else}
        <div class="intro__step" out:pageOut={{ way }} use:land>
          {#if step === "welcome"}
            <img class="intro__portrait" src={madeBy} alt="" draggable="false" />
            <h1 class="intro__title">{words.madeBy}</h1>
            <p class="intro__credit">
              {words.credit}
              <button class="intro__link" type="button" title={words.artistTitle} onclick={() => void openPage("artist")}>
                {words.artist}
              </button>
            </p>
          {:else if step === "about"}
            <h1 class="intro__title">{words.aboutTitle}</h1>
            {#each words.aboutLines as line, index (index)}
              <p class="intro__line">{line}</p>
            {/each}
          {:else if step === "picture" && picture !== undefined}
            <h1 class="intro__title">{words.pictureTitle}</h1>
            <p class="intro__line">{words.pictureLine}</p>
            <div class="intro__picture">{@render picture()}</div>
            <p class="intro__small">{words.pictureLater}</p>
          {:else if step === "discord" && discordPicture !== undefined}
            <h1 class="intro__title">{words.discordTitle}</h1>
            <p class="intro__line">{words.discordLine}</p>
            <div class="intro__picture">{@render discordPicture()}</div>
            <button class="button button--quiet corner intro__skip" type="button" onclick={() => go(1)}>{words.discordSkip}</button>
            <p class="intro__small">{words.discordLater}</p>
          {:else if step === "sky"}
            <h1 class="intro__title">{words.skyTitle}</h1>
            <p class="intro__line">{words.skyLine}</p>
            <div class="intro__picture">
              {#if skyOn}
                <button class="button button--line corner" type="button" onclick={skyOff}>
                  {words.skyOff}
                </button>
              {:else}
                <button class="button button--line corner" type="button" disabled={locating} onclick={() => void useLocation()}>
                  {locating ? settingsWords.skyLocating : settingsWords.skyUseLocation}
                </button>
              {/if}
            </div>
            <p class="intro__small" role="status">{skyOn ? words.skyOn : (skyNotice ?? "")}</p>
            <p class="intro__small">{words.skyNote}</p>
          {:else if step === "friends"}
            <h1 class="intro__title">{words.friendsTitle}</h1>
            <p class="intro__line">{friendWords.settingsLine}</p>
            <div class="intro__choices" role="radiogroup" aria-label={words.friendsTitle}>
              {#each [true, false] as on (on)}
                <button
                  class="button corner"
                  class:button--solid={friendsNow?.chosen === true && friendsNow.on === on}
                  class:button--line={!(friendsNow?.chosen === true && friendsNow.on === on)}
                  type="button"
                  role="radio"
                  aria-checked={friendsNow?.chosen === true && friendsNow.on === on}
                  disabled={friendsBusy}
                  onclick={() => void chooseFriends(on)}
                >
                  {on ? friendWords.turnOn : words.friendsNo}
                </button>
              {/each}
            </div>
            <div class="intro__felt"><Confirm said={success.at === "friends" ? felt.saved : null} stamp={success.stamp} /></div>
            <p class="intro__small" role="status">
              {friendsNotice ?? (friendsNow?.chosen ? (friendsNow.on ? words.friendsOn : words.friendsOff) : "")}
            </p>
            <p class="intro__small">{words.friendsNote}</p>
          {:else}
            <h1 class="intro__title">{words.privacyTitle}</h1>
            {#each words.privacyLines as line, index (index)}
              <p class="intro__line">{line}</p>
            {/each}
            <label class="intro__switch">
              <input
                type="checkbox"
                checked={usage === true}
                disabled={usage === null && usageError === null}
                onchange={(event) => void chooseUsage(event.currentTarget.checked)}
              />
              <span>{words.usageChoice}</span>
              <Confirm said={success.at === "usage" ? felt.saved : null} stamp={success.stamp} />
            </label>
            {#if usageError !== null}
              <p class="intro__small" role="alert">{usageError}</p>
            {/if}
            <!-- Off until chosen here or in Settings: the same value, the same words. -->
            <label class="intro__switch">
              <input
                type="checkbox"
                checked={discordPresence.on}
                disabled={discordAvailable === false}
                onchange={(event) => chooseDiscord(event.currentTarget)}
              />
              <span>{settingsWords.discordName}</span>
              <Confirm said={success.at === "discord" ? felt.saved : null} stamp={success.stamp} />
            </label>
            {#if discordAvailable === false}
              <p class="intro__small">{settingsWords.discordUnavailable}</p>
            {/if}
            {#if discordNotice !== null}
              <p class="intro__small" role="alert">{discordNotice}</p>
            {/if}
            <p class="intro__small">
              {words.agreeBefore}<button class="intro__link" type="button" onclick={() => read("terms")}>{words.agreeTerms}</button>{words.agreeMiddle}<button class="intro__link" type="button" onclick={() => read("privacy")}>{words.agreePrivacy}</button>{words.agreeAfter}
            </p>
          {/if}
        </div>
      {/if}
    {/key}
  </div>

  <div class="intro__bar" class:intro__bar--away={reading !== null} inert={reading !== null}>
    <!-- One page has no place among others to show, and nothing to skip to. -->
    <div class="intro__dots" aria-hidden="true">
      {#if steps.length > 1}
        {#each steps as one, index (one)}
          <span class="intro__dot" class:intro__dot--on={index === at}></span>
        {/each}
      {/if}
    </div>
    <div class="intro__actions">
      {#if at > 0}
        <button class="button button--quiet corner" type="button" onclick={() => go(-1)}>
          <span class="intro__word">{words.back}</span>
        </button>
      {:else if steps.length > 1}
        <button class="button button--quiet corner" type="button" onclick={finish}>
          <span class="intro__word">{words.skip}</span>
        </button>
      {/if}
      {#if at < steps.length - 1}
        <button class="button button--solid corner" type="button" onclick={() => go(1)}>
          <span class="intro__word">{words.next}</span>
        </button>
      {:else}
        <button class="button button--solid corner" type="button" onclick={finish}>
          <span class="intro__word">{words.start}</span>
        </button>
      {/if}
    </div>
  </div>
</div>
<style>
  .intro {
    height: 100%;
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    padding: var(--s8) var(--s12) var(--s6);
  }

  /* One place for every page. The page going away and the one arriving share it for a moment,
     so nothing below them jumps while they cross. */
  .intro__stage {
    display: grid;
    min-height: 0;
    overflow-x: clip;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--rule) transparent;
  }

  .intro__step,
  .intro__reading {
    grid-area: 1 / 1;
  }

  /* A page's own control (the picture chooser) spans the page and centres itself on the same
     line as the heading. */
  .intro__picture {
    width: 100%;
    display: grid;
    justify-items: center;
  }

  .intro__step {
    align-self: center;
    justify-self: center;
    width: min(460px, 100%);
    display: grid;
    justify-items: center;
    gap: var(--s3);
    text-align: center;
  }

  .intro__portrait {
    width: 112px;
    height: 112px;
    margin-bottom: var(--s3);
    border-radius: 50%;
    object-fit: cover;
    box-shadow: 0 0 0 1px var(--rule-soft);
  }

  .intro__title {
    font: var(--text-display);
    letter-spacing: var(--track-title);
  }

  .intro__line {
    color: var(--fg-soft);
    max-width: 44ch;
  }

  .intro__credit,
  .intro__small {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .intro__link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg);
    font: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }

  /* Room for the "Saved" moment under the friends choice, kept so nothing moves when it comes. */
  .intro__felt {
    display: flex;
    justify-content: center;
    min-height: 24px;
  }

  .intro__skip {
    justify-self: center;
    margin-inline: auto;
  }

  /* Two choices of one width, so the space between them is on the middle line. */
  .intro__choices {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    justify-content: center;
    gap: var(--s3);
    margin-top: var(--s3);
  }

  .intro__switch {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin-top: var(--s3);
    text-align: left;
  }

  .intro__bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: var(--s6);
    transition: opacity var(--t-state) var(--ease);
  }

  /* The bar steps aside while a document is open, and comes back with the page. */
  .intro__bar--away {
    opacity: 0;
  }

  /* A button that says something new shows its new word arriving. */
  .intro__word {
    display: inline-block;
    animation: intro-word var(--t-enter) var(--ease-enter) both;
  }

  @keyframes intro-word {
    from {
      opacity: 0;
      transform: translateY(3px);
    }
  }

  .intro__dots {
    display: flex;
    gap: var(--s2);
  }

  .intro__dot {
    width: 6px;
    height: 6px;
    border-radius: 3px;
    background: var(--rule);
    transition:
      background var(--t-move) var(--ease),
      width var(--t-move) var(--ease);
  }

  /* The dot of the page on show draws out into a short bar, and gives way to the next. */
  .intro__dot--on {
    width: 18px;
    background: var(--fg);
  }

  .intro__actions {
    display: flex;
    gap: var(--s2);
  }

  .intro__reading {
    display: grid;
    align-content: start;
    gap: var(--s4);
    width: min(720px, 100%);
    justify-self: center;
  }

  .intro__back {
    width: 32px;
    padding: 0;
  }

  @media (prefers-reduced-motion: reduce) {
    .intro__dot,
    .intro__bar {
      transition: none;
    }

    .intro__word {
      animation: none;
    }
  }
</style>
