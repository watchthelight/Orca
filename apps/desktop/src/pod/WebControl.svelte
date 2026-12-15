<!-- <wtl> project: orca | file: apps/desktop/src/pod/WebControl.svelte | author: watchthelight </wtl> -->
<!-- The host's panel for Web Control: turn it on to show a QR code a phone on the same network
     scans to control the Pod (docs/decisions/0016-web-control-from-a-phone.md). -->
<script lang="ts">
  import type { Role } from "../lib/pod";
  import { onMount } from "svelte";
  import qrcode from "qrcode-generator";
  import {
    webControlOpened,
    webControlStart,
    webControlStop,
    type WebControlMode,
    type WebControlOpened,
  } from "../lib/shell";
  import { pod as words } from "../strings/pod";
  import Icon from "../ui/Icon.svelte";
  import { body } from "../lib/enter";

  // The phone is the remote of whoever turns this on: a guest's phone does what the guest may
  // do, through the host. What each way of connecting sends is said before it is started (the
  // hints under the two buttons); once it runs, the panel shows only what the phone needs.
  let { onclose }: { role: Role; onclose: () => void } = $props();

  let opened = $state<WebControlOpened | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  /** Whether it is known yet if the room is open. Until then the panel shows neither face, so
   *  a room that is open is not shown as two choices for a moment first. */
  let known = $state(false);

  // Which network the open room is reached over, read back from its URL.
  const relayOn = $derived(opened !== null && opened.url.includes("api.orca.watchthelight.org"));

  onMount(async () => {
    try {
      opened = await webControlOpened();
    } catch {
      opened = null;
    }
    known = true;
  });

  async function start(mode: WebControlMode): Promise<void> {
    busy = true;
    error = null;
    try {
      opened = await webControlStart(mode);
    } catch (e) {
      error = words.webControl.failed(String(e));
    } finally {
      busy = false;
    }
  }

  async function stop(): Promise<void> {
    try {
      await webControlStop();
    } catch {
      /* already off */
    }
    opened = null;
  }

  const qr = $derived.by(() => {
    if (!opened) return "";
    const code = qrcode(0, "M");
    code.addData(opened.url);
    code.make();
    return code.createSvgTag({ cellSize: 6, margin: 2, scalable: true });
  });
</script>

<section class="wc" aria-labelledby="wc-title">
  <header class="wc__head">
    <button class="icon-button corner" type="button" aria-label={words.close} title={words.close} onclick={onclose}>
      <Icon name="arrow-left" />
    </button>
    <h2 id="wc-title" class="wc__title">{words.webControl.title}</h2>
  </header>

  <!-- The two choices and the code take each other's place in one crossing, in the time of a
       change of state (lib/enter.ts, body). Nothing slides and nothing comes part by part: the
       code is where it will stay from its first frame, so a phone can be held up to it at once. -->
  <div class="wc__bodies">
  {#if known}
  {#key opened !== null}
  <div class="wc__body" transition:body>
    {#if opened}
      <!-- The QR is drawn from the room's own address and token; no outside resource is loaded. -->
      <div class="wc__qr">{@html qr}</div>
      <!-- The same address as text, for a phone that cannot scan: it can be selected and typed. -->
      <code class="wc__link" aria-label={words.webControl.address}>{opened.url}</code>
      <button class="button button--line corner wc__act" type="button" onclick={stop}>{words.webControl.stop}</button>
    {:else}
      <!-- Each way of connecting with what it costs under it, so the choice is made knowing it. -->
      <div class="wc__choice">
        <button class="button button--line corner wc__act" type="button" onclick={() => start("local")} disabled={busy}>
          {words.webControl.localStart}
        </button>
        <p class="note">{words.webControl.localHint}</p>
      </div>
      <div class="wc__choice">
        <button class="button button--line corner wc__act" type="button" onclick={() => start("relay")} disabled={busy}>
          {words.webControl.anyStart}
        </button>
        <p class="note">{words.webControl.anyHint}</p>
      </div>
      <p class="wc__line" class:wc__line--none={!busy && error === null} role="status">
        {busy ? words.webControl.starting : (error ?? "")}
      </p>
    {/if}
  </div>
  {/key}
  {/if}
  </div>
</section>

<style>
  .wc {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
  }

  /* The same head as the other panels beside the stage. */
  .wc__head {
    display: flex;
    align-items: center;
    gap: var(--s1);
    height: 40px;
    margin-left: calc(-1 * var(--s1));
    min-width: 0;
  }

  .wc__title {
    font: var(--text-heading);
  }

  .wc__body {
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--rule) transparent;
    max-width: 420px;
    padding: var(--s2) var(--s2) var(--s4) 0;
  }

  /* Both faces in one cell: while they cross, neither pushes the other. */
  .wc__bodies {
    min-height: 0;
    display: grid;
  }

  .wc__bodies > .wc__body {
    grid-area: 1 / 1;
  }

  .wc__body p {
    margin: 0;
  }

  .wc__choice {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }

  /* A button as wide as its word, at the left edge the text under it starts from. */
  .wc__act {
    align-self: flex-start;
  }

  .wc__line {
    font: var(--text-body);
    color: var(--fg);
    user-select: text;
    -webkit-user-select: text;
  }

  /* Kept in the page while empty, so a screen reader hears the words when they come. */
  .wc__line--none {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .wc__qr {
    align-self: flex-start;
    background: #fff;
    border-radius: var(--s3);
    padding: var(--s3);
    width: min(240px, 100%);
  }

  .wc__qr :global(svg) {
    display: block;
    width: 100%;
    height: auto;
  }

  /* As wide as the code above it, so the address reads as its caption. */
  .wc__link {
    max-width: 240px;
    font: var(--text-instrument);
    color: var(--fg-soft);
    word-break: break-all;
    user-select: text;
    -webkit-user-select: text;
  }
</style>
