<!-- <wtl> project: orca | file: apps/desktop/src/pod/Compact.svelte | author: watchthelight </wtl> -->
<!-- The compact player: the Pod in a window of 360 by 160. The cover, what plays and who made
     it, one line on how the Pod stands beside the mark that fills when the two players are
     held together, the three playback controls and the other person. All of it is a handle for
     moving the window, except the controls. Somebody at the door is answered here, and a Pod
     that is over says why. Everything else is in the full window, one control away. -->
<script lang="ts">
  import { body } from "../lib/enter";
  import * as frame from "../chrome/window";
  import type { ArtSource } from "../lib/art";
  import { friend, pictureOf, matchDigits, type PodView, type Refusal, type Telemetry } from "../lib/pod";
  import type { PodLink } from "../lib/session.svelte";
  import { overReason, standing, steerOff } from "../lib/standing";
  import { chrome } from "../strings/chrome";
  import { pod as words } from "../strings/pod";
  import Avatar from "../ui/Avatar.svelte";
  import Icon from "../ui/Icon.svelte";
  import Artwork from "./Artwork.svelte";

  let {
    view,
    telemetry,
    art,
    link,
    notice,
    onTop,
    onfull,
    ontop,
    onhome,
    onrefused,
  }: {
    view: PodView;
    telemetry: Telemetry | null;
    art: ArtSource;
    link: PodLink;
    /** Something that did not work, in words, for as long as it is worth reading. */
    notice: string | null;
    /** Whether the window is kept above other windows. */
    onTop: boolean;
    /** Goes back to the full window. */
    onfull: () => void;
    /** Keeps the window above other windows, or stops. */
    ontop: (onTop: boolean) => void;
    /** Leaves a Pod that is over. */
    onhome: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  const item = $derived(view.queue.current);
  const asking = $derived(view.role === "host" ? view.asking : null);
  /** The host offers this side the Pod (2.5.5): the question takes the player's place. */
  const offered = $derived(
    view.role === "guest" && view.offer !== null && view.offer !== undefined && view.offer === view.you
      ? view.host
      : null,
  );
  let accepting = $state(false);
  $effect(() => {
    if (offered === null) accepting = false;
  });
  async function answerOffer(accept: boolean): Promise<void> {
    accepting = accept;
    const refusal = await link.send({ do: "answer_offer", accept });
    if (refusal !== null) {
      accepting = false;
      onrefused(refusal);
    }
  }
  const other = $derived(friend(view));
  const phase = $derived(view.playback.timeline.state);
  /** The Pod plays or is about to, so the button in the middle pauses. */
  const going = $derived(phase === "playing" || phase === "preparing");
  const off = $derived(steerOff(view));
  const line = $derived(standing(view, telemetry));
  const reason = $derived(overReason(view));

  async function ask(command: Parameters<PodLink["send"]>[0]): Promise<void> {
    const refusal = await link.send(command);
    if (refusal !== null) onrefused(refusal);
  }

  function act(command: Parameters<PodLink["send"]>[0]): void {
    if (off === null) void ask(command);
  }
</script>

<section class="compact" data-tauri-drag-region="deep" aria-label={words.compactPlayer}>
  <div class="compact__art">
    <Artwork {view} {art} />
    {#if asking !== null && item === null}
      <Avatar name={asking.name} hue={asking.avatar.hue} size={56} away />
    {/if}
  </div>

  <div class="compact__side">
    <!-- A question to let somebody in, the player, or the Pod's end: one takes the other's
         place in the same box, the two crossing once (lib/enter.ts, body). -->
    {#key reason !== null ? "over" : asking !== null ? "asks" : offered !== null ? "offer" : "player"}
    <div class="compact__which" transition:body>
    {#if reason !== null}
      <p class="compact__reason" role="status">{reason}</p>
      <div class="compact__foot">
        <button class="button button--line corner compact__word" type="button" onclick={onhome}>
          {words.home}
        </button>
      </div>
    {:else if asking !== null}
      <div class="compact__names" role="group" aria-labelledby="compact-asks">
        <p id="compact-asks" class="compact__asks" title={words.wantsToJoin(asking.name)}>
          {words.wantsToJoin(asking.name)}
        </p>
        <p class="compact__digits">{matchDigits(asking.match_number)}</p>
        <p class="compact__under">{notice ?? words.sameNumberAtFriend}</p>
      </div>
      <div class="compact__foot compact__foot--words">
        <button
          class="button button--solid corner compact__word"
          type="button"
          onclick={() => void ask({ do: "answer", admit: true })}
        >
          {words.admit}
        </button>
        <button
          class="button button--line corner compact__word"
          type="button"
          onclick={() => void ask({ do: "answer", admit: false })}
        >
          {words.decline}
        </button>
      </div>
    {:else if offered !== null}
      <div class="compact__names" role="group" aria-labelledby="compact-offer">
        <p id="compact-offer" class="compact__asks" title={words.offerToYou(offered.name)}>
          {accepting ? words.offerStarting : words.offerToYou(offered.name)}
        </p>
        <p class="compact__under">{notice ?? words.offerAcceptHint}</p>
      </div>
      <div class="compact__foot compact__foot--words">
        <button
          class="button button--solid corner compact__word"
          type="button"
          disabled={accepting || view.can_host === false}
          title={view.can_host === false ? words.offerCantHost : words.offerAcceptHint}
          onclick={() => void answerOffer(true)}
        >
          {words.offerAccept}
        </button>
        <button
          class="button button--line corner compact__word"
          type="button"
          disabled={accepting}
          onclick={() => void answerOffer(false)}
        >
          {words.offerDecline}
        </button>
      </div>
    {:else}
      <div class="compact__names">
        {#if item === null}
          <h1 class="compact__title compact__title--idle">{words.nothingPlaying}</h1>
        {:else}
          <h1 class="compact__title" title={item.track.title}>{item.track.title}</h1>
          <p class="compact__by" title={item.track.artists.join(", ")}>
            {item.track.artists.join(", ")}
          </p>
        {/if}
        <p class="compact__line" role="status" title={notice ?? line.text}>
          {#if notice === null}
            <span
              class="compact__dot"
              class:compact__dot--settled={line.settled}
              aria-hidden="true"
            ></span>
          {/if}
          <span class="compact__says">{notice ?? line.text}</span>
        </p>
      </div>
      <div class="compact__foot">
        <div class="compact__transport">
          <button
            class="icon-button corner compact__step"
            type="button"
            aria-label={words.previous}
            aria-disabled={off !== null}
            title={off ?? words.previous}
            onclick={() => act({ do: "previous" })}
          >
            <Icon name="previous" size={16} />
          </button>
          <button
            class="compact__play"
            type="button"
            aria-label={going ? words.pause : words.play}
            aria-disabled={off !== null}
            title={off ?? (going ? words.pause : words.play)}
            onclick={() => act({ do: going ? "pause" : "play" })}
          >
            <Icon name={going ? "pause" : "play"} size={16} />
          </button>
          <button
            class="icon-button corner compact__step"
            type="button"
            aria-label={words.next}
            aria-disabled={off !== null}
            title={off ?? words.next}
            onclick={() => act({ do: "next" })}
          >
            <Icon name="next" size={16} />
          </button>
        </div>
        {#if other !== null}
          <span class="compact__friend" title={other.name}>
            <Avatar
              name={other.name}
              hue={other.avatar.hue}
              picture={pictureOf(view, other.id)}
              size={24}
              away={other.presence !== "here"}
            />
            <span class="sr">{other.name}</span>
          </span>
        {:else if view.role === "host"}
          <span class="compact__friend" title={words.waitingForFriend}>
            <Avatar size={24} />
          </span>
        {/if}
      </div>
    {/if}
    </div>
    {/key}

    <!-- Last in the document, so the keyboard reaches playback before the window. -->
    <div class="compact__window">
      <button
        class="icon-button corner compact__cap"
        type="button"
        aria-label={words.alwaysOnTop}
        aria-pressed={onTop}
        title={words.alwaysOnTop}
        onclick={() => ontop(!onTop)}
      >
        <Icon name={onTop ? "pin-on" : "pin"} size={16} />
      </button>
      <button
        class="icon-button corner compact__cap"
        type="button"
        aria-label={words.fullWindow}
        title={words.fullWindow}
        onclick={onfull}
      >
        <Icon name="expand" size={16} />
      </button>
      <button
        class="icon-button corner compact__cap"
        type="button"
        aria-label={chrome.close}
        title={chrome.close}
        onclick={() => void frame.close()}
      >
        <Icon name="x" size={16} />
      </button>
    </div>
  </div>
</section>

<style>
  /* The cover is a square of the window's whole height, flush with three of its edges. */
  .compact {
    height: 100%;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    cursor: default;
  }

  /* Without a cover there is a quiet tile, never an invented picture. */
  .compact__art {
    position: relative;
    height: 100%;
    aspect-ratio: 1;
    display: grid;
    place-items: center;
    overflow: hidden;
    background: var(--wash-strong);
  }

  /* The top keeps clear of the window's own three controls. */
  .compact__side {
    position: relative;
    min-width: 0;
    min-height: 0;
    display: grid;
    padding: 30px var(--s3) var(--s3) 14px;
  }

  /* What the side shows, in one cell: while two cross they fill the same box. */
  .compact__which {
    grid-area: 1 / 1;
    min-width: 0;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
  }

  .compact__names {
    min-width: 0;
    display: grid;
    align-content: start;
  }

  .compact__title {
    font: var(--text-label);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .compact__title--idle {
    color: var(--fg-soft);
  }

  .compact__by {
    font: var(--text-meta);
    color: var(--fg-soft);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* How the Pod stands. One line as a rule, two when something is wrong and takes a sentence. */
  .compact__line {
    display: flex;
    align-items: baseline;
    gap: 6px;
    margin-top: 6px;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .compact__says {
    min-width: 0;
    overflow: hidden;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  /* Hollow until the two players are held together, then filled. It does not move. */
  .compact__dot {
    flex: none;
    width: 7px;
    height: 7px;
    border: 1px solid var(--fg-soft);
    border-radius: 50%;
  }

  .compact__dot--settled {
    border-color: var(--presence);
    background: var(--presence);
  }

  .compact__foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 32px;
  }

  .compact__foot--words {
    justify-content: flex-start;
    gap: var(--s2);
  }

  /* The steps hang out to the left by their own padding, so their shapes line up with the
     text above. */
  .compact__transport {
    display: flex;
    align-items: center;
    gap: var(--s1);
    margin-left: -6px;
  }

  .compact__step {
    width: 28px;
    height: 28px;
    color: var(--fg);
  }

  /* The one filled control. */
  .compact__play {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--solid);
    color: var(--on-solid);
    transition:
      background-color var(--t-press) var(--ease),
      scale var(--t-press) var(--ease);
  }

  .compact__play:hover {
    background: var(--solid-hover);
  }

  .compact__play:active {
    background: var(--solid-press);
    scale: 0.97;
  }

  .compact__play[aria-disabled="true"]:hover,
  .compact__play[aria-disabled="true"]:active {
    background: var(--solid);
    scale: none;
  }

  .compact__friend {
    display: grid;
  }

  .compact__window {
    position: absolute;
    top: var(--s1);
    right: var(--s1);
    display: flex;
  }

  .compact__cap {
    width: 26px;
    height: 24px;
  }

  .compact__cap[aria-pressed="true"] {
    color: var(--fg);
  }

  /* Somebody asks to come in: the name, the number both sides compare, and the answer. */
  .compact__asks {
    font: var(--text-strong);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .compact__digits {
    font: var(--text-code-small);
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.24em;
  }

  .compact__under {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .compact__word {
    height: 28px;
    padding: 0 var(--s3);
    font: var(--text-meta);
    font-weight: 600;
  }

  /* The Pod is over: why, and the way on. */
  .compact__reason {
    font: var(--text-body);
    overflow: hidden;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
  }

  @media (forced-colors: active) {
    .compact__play {
      border: 1px solid ButtonText;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .compact__play {
      transition: none;
    }
  }
</style>
