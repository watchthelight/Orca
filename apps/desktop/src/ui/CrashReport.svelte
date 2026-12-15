<!-- <wtl> project: orca | file: apps/desktop/src/ui/CrashReport.svelte | author: watchthelight </wtl> -->
<!-- Asked once after a run of Orca that ended badly: the note about how it ended, open to read,
     a box for what the listener was doing, and the choice to send it or throw it away. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { dialogOut } from "../lib/enter";
  import { crashForget, crashSend, reason, type CrashNote } from "../lib/shell";
  import { help as words } from "../strings/help";

  let { crash, ondone }: { crash: CrashNote; ondone: () => void } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);
  let note = $state("");
  let replyTo = $state("");
  let withLog = $state(true);
  let step = $state<"asking" | "sending" | "sent">("asking");
  let reference = $state("");
  let failure = $state<string | null>(null);

  const when = $derived(
    new Date(crash.when_ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }),
  );

  onMount(() => {
    dialog?.showModal();
    return () => dialog?.close();
  });

  async function send(): Promise<void> {
    failure = null;
    step = "sending";
    try {
      reference = await crashSend(crash.id, note, replyTo, withLog);
      step = "sent";
    } catch (error) {
      step = "asking";
      failure = words.sendFailed(reason(error));
    }
  }

  async function dismiss(): Promise<void> {
    await crashForget(crash.id).catch(() => {});
    ondone();
  }
</script>

<dialog
  class="report surface corner"
  out:dialogOut
  aria-labelledby="crash-title"
  bind:this={dialog}
  oncancel={(event) => {
    event.preventDefault();
    if (step === "sent") ondone();
  }}
>
  <h2 id="crash-title" class="report__title">{words.crashTitle}</h2>
  {#if step === "sent"}
    <p class="report__line" role="status">{words.sent(reference)}</p>
    <div class="report__actions">
      <button class="button button--solid corner" type="button" onclick={ondone}>{words.close}</button>
    </div>
  {:else}
    <p class="report__line">{words.crashLine(when)}</p>
    <label class="report__label" for="crash-note">{words.crashNote}</label>
    <textarea id="crash-note" class="field corner report__note" rows="3" maxlength="4000" bind:value={note}></textarea>
    <label class="report__label" for="crash-reply">{words.replyTo}</label>
    <input
      id="crash-reply"
      class="field corner"
      type="email"
      autocomplete="email"
      spellcheck="false"
      bind:value={replyTo}
    />
    <label class="report__check">
      <input type="checkbox" bind:checked={withLog} />
      {words.crashWithLog}
    </label>
    <details class="report__details">
      <summary>{words.crashDetails}</summary>
      <pre class="report__log">{crash.text}</pre>
    </details>
    {#if failure !== null}
      <p class="report__small" role="status">{failure}</p>
    {/if}
    <div class="report__actions">
      <button class="button button--line corner" type="button" disabled={step === "sending"} onclick={() => void dismiss()}>
        {words.dontSend}
      </button>
      <button class="button button--solid corner" type="button" disabled={step === "sending"} onclick={() => void send()}>
        {step === "sending" ? words.sending : words.sendReport}
      </button>
    </div>
  {/if}
</dialog>

<style>
  .report {
    width: 520px;
    max-width: calc(100% - 2 * var(--s6));
    max-height: calc(100% - 2 * var(--s6));
    margin: auto;
    padding: var(--s6);
    overflow-y: auto;
  }

  .report[open] {
    display: grid;
    gap: var(--s2);
  }

  .report::backdrop {
    background: rgb(30 22 18 / 0.3);
  }

  .report__title {
    font: var(--text-heading);
  }

  .report__label {
    margin-top: var(--s2);
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg-soft);
  }

  .report__note {
    height: auto;
    padding-block: var(--s2);
    resize: vertical;
    font: inherit;
  }

  .report__check {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-top: var(--s2);
  }

  .report__line,
  .report__small {
    color: var(--fg-soft);
  }

  .report__small {
    font: var(--text-meta);
  }

  .report__details summary {
    cursor: pointer;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .report__log {
    max-height: 160px;
    margin-top: var(--s2);
    overflow: auto;
    font: var(--text-meta);
    font-family: var(--font-mono);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--fg-soft);
    user-select: text;
    -webkit-user-select: text;
  }

  .report__actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--s2);
    margin-top: var(--s4);
  }
</style>
