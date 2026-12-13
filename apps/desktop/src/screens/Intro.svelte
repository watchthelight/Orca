<!-- <wtl> project: orca | file: apps/desktop/src/screens/Intro.svelte | author: watchthelight </wtl> -->
<!-- The intro: who made Orca, what it does, the picture the listener may use, and what Orca does
     with their data. Shown once to everyone who has not seen this version's intro, and again
     from Settings. Every step can be skipped, and nothing here is sent anywhere: the usage
     switch only takes effect from now on, and only when it is turned on. -->
<script lang="ts">
  import madeBy from "../assets/made-by.webp";
  import privacyText from "../../../../docs/legal/privacy.md?raw";
  import termsText from "../../../../docs/legal/terms.md?raw";
  import type { Snippet } from "svelte";
  import { openPage, usageSet } from "../lib/shell";
  import { intro as words } from "../strings/intro";
  import Doc from "../ui/Doc.svelte";
  import Icon from "../ui/Icon.svelte";

  let {
    picture = undefined,
    ondone,
  }: {
    /** The step about the listener's picture, when this build can offer one. */
    picture?: Snippet | undefined;
    ondone: () => void;
  } = $props();

  type Step = "welcome" | "about" | "picture" | "privacy";
  const steps = $derived<Step[]>(
    picture === undefined ? ["welcome", "about", "privacy"] : ["welcome", "about", "picture", "privacy"],
  );
  let at = $state(0);
  const step = $derived(steps[Math.min(at, steps.length - 1)] ?? "welcome");
  let usage = $state(false);
  let reading = $state<"privacy" | "terms" | null>(null);

  async function finish(): Promise<void> {
    if (usage) await usageSet(true).catch(() => {});
    ondone();
  }
</script>

<div class="intro" aria-label={words.label}>
  {#if reading !== null}
    <div class="intro__reading">
      <button class="button button--quiet corner intro__back" type="button" aria-label={words.back} onclick={() => (reading = null)}>
        <Icon name="arrow-left" />
      </button>
      <Doc source={reading === "privacy" ? privacyText : termsText} />
    </div>
  {:else}
    <div class="intro__step">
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
        {@render picture()}
        <p class="intro__small">{words.pictureLater}</p>
      {:else}
        <h1 class="intro__title">{words.privacyTitle}</h1>
        {#each words.privacyLines as line, index (index)}
          <p class="intro__line">{line}</p>
        {/each}
        <label class="intro__switch">
          <input type="checkbox" bind:checked={usage} />
          <span>{words.usageChoice}</span>
        </label>
        <p class="intro__small">{words.usageNote}</p>
        <p class="intro__small">
          {words.agreeBefore}<button class="intro__link" type="button" onclick={() => (reading = "terms")}>{words.agreeTerms}</button>{words.agreeMiddle}<button class="intro__link" type="button" onclick={() => (reading = "privacy")}>{words.agreePrivacy}</button>{words.agreeAfter}
        </p>
      {/if}
    </div>

    <div class="intro__bar">
      <div class="intro__dots" aria-hidden="true">
        {#each steps as one, index (one)}
          <span class="intro__dot" class:intro__dot--on={index === at}></span>
        {/each}
      </div>
      <div class="intro__actions">
        {#if at > 0}
          <button class="button button--quiet corner" type="button" onclick={() => (at -= 1)}>{words.back}</button>
        {:else}
          <button class="button button--quiet corner" type="button" onclick={() => void finish()}>{words.skip}</button>
        {/if}
        {#if at < steps.length - 1}
          <button class="button button--solid corner" type="button" onclick={() => (at += 1)}>{words.next}</button>
        {:else}
          <button class="button button--solid corner" type="button" onclick={() => void finish()}>{words.start}</button>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .intro {
    height: 100%;
    display: grid;
    grid-template-rows: 1fr auto;
    padding: var(--s8) var(--s12) var(--s6);
    overflow-y: auto;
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
    font: 600 26px/34px var(--font-display);
    letter-spacing: -0.01em;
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
  }

  .intro__dots {
    display: flex;
    gap: var(--s2);
  }

  .intro__dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--rule);
    transition: background var(--t-move) var(--ease);
  }

  .intro__dot--on {
    background: var(--fg);
  }

  .intro__actions {
    display: flex;
    gap: var(--s2);
  }

  .intro__reading {
    grid-row: 1 / -1;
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
    .intro__dot {
      transition: none;
    }
  }
</style>
