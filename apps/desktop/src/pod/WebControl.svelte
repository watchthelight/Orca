<!-- <wtl> project: orca | file: apps/desktop/src/pod/WebControl.svelte | author: watchthelight </wtl> -->
<!-- The host's panel for Web Control: turn it on to show a QR code a phone on the same network
     scans to control the Pod (docs/decisions/0016-web-control-from-a-phone.md). -->
<script lang="ts">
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

  let { onclose }: { onclose: () => void } = $props();

  let opened = $state<WebControlOpened | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);

  // Which network the open room is reached over, read back from its URL.
  const relayOn = $derived(opened !== null && opened.url.includes("api.orca.watchthelight.org"));

  onMount(async () => {
    try {
      opened = await webControlOpened();
    } catch {
      opened = null;
    }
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
    <button class="icon-button corner" type="button" aria-label={words.close} onclick={onclose}>
      <Icon name="arrow-left" />
    </button>
    <h2 id="wc-title" class="wc__title">{words.webControl.title}</h2>
  </header>

  <p class="wc__explain">{words.webControl.explain}</p>

  {#if opened}
    <!-- The QR is drawn from the room's own address and token; no outside resource is loaded. -->
    <div class="wc__qr">{@html qr}</div>
    <p class="wc__where">{relayOn ? words.webControl.onRelay : words.webControl.onLocal}</p>
    <p class="wc__link">
      {words.webControl.link}
      <code>{opened.url}</code>
    </p>
    <p class="wc__warn">{relayOn ? words.webControl.relayWarning : words.webControl.warning}</p>
    <button class="button" type="button" onclick={stop}>{words.webControl.stop}</button>
  {:else}
    {#if error}<p class="wc__error" role="alert">{error}</p>{/if}
    <div class="wc__choice">
      <button class="button" type="button" onclick={() => start("local")} disabled={busy}>
        {busy ? words.webControl.starting : words.webControl.localStart}
      </button>
      <p class="wc__hint">{words.webControl.localHint}</p>
      <button class="button" type="button" onclick={() => start("relay")} disabled={busy}>
        {busy ? words.webControl.starting : words.webControl.anyStart}
      </button>
      <p class="wc__hint">{words.webControl.anyHint}</p>
    </div>
    <p class="wc__warn">{words.webControl.firewall}</p>
  {/if}
</section>

<style>
  .wc {
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    height: 100%;
    overflow-y: auto;
    padding: var(--s5);
    max-width: 420px;
  }
  .wc__head {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-left: calc(-1 * (32px + var(--s2)));
  }
  .wc__title {
    font-size: var(--text-lg);
    font-weight: 650;
  }
  .wc__explain {
    color: var(--ink-soft);
  }
  .wc__qr {
    align-self: center;
    background: #fff;
    border-radius: var(--r3);
    padding: var(--s3);
    width: min(260px, 70vw);
  }
  .wc__qr :global(svg) {
    display: block;
    width: 100%;
    height: auto;
  }
  .wc__link {
    font-size: var(--text-sm);
    color: var(--ink-soft);
    word-break: break-all;
  }
  .wc__link code {
    display: block;
    margin-top: var(--s1);
    font-family: var(--font-mono);
    color: var(--ink);
  }
  .wc__warn {
    font-size: var(--text-sm);
    color: var(--ink-soft);
  }
  .wc__where {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--ink);
  }
  .wc__choice {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }
  .wc__hint {
    font-size: var(--text-sm);
    color: var(--ink-soft);
    margin-bottom: var(--s3);
  }
  .wc__error {
    color: var(--warn, #e0785a);
  }
  @media (prefers-reduced-motion: reduce) {
    .wc {
      scroll-behavior: auto;
    }
  }
</style>
