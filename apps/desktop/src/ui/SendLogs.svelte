<!-- <wtl> project: orca | file: apps/desktop/src/ui/SendLogs.svelte | author: watchthelight </wtl> -->
<!-- "Send logs": a box for what went wrong, an optional address for an answer, and the log as
     it will be sent, open to read. Nothing goes until Send is pressed. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { dialogOut } from "../lib/enter";
  import { logsPreview, logsSend, reason, type LogsPreview } from "../lib/shell";
  import { help as words } from "../strings/help";

  let { onclose }: { onclose: () => void } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);
  let preview = $state<LogsPreview | null>(null);
  let note = $state("");
  let replyTo = $state("");
  let step = $state<"typing" | "sending" | "sent">("typing");
  let reference = $state("");
  let failure = $state<string | null>(null);

  onMount(() => {
    dialog?.showModal();
    logsPreview().then(
      (found) => (preview = found),
      (error: unknown) => (failure = words.sendFailed(reason(error))),
    );
    return () => dialog?.close();
  });

  async function send(): Promise<void> {
    failure = null;
    step = "sending";
    try {
      reference = await logsSend(note, replyTo);
      step = "sent";
    } catch (error) {
      step = "typing";
      failure = words.sendFailed(reason(error));
    }
  }
</script>

<dialog
  class="report surface corner"
  out:dialogOut
  aria-labelledby="logs-title"
  bind:this={dialog}
  oncancel={(event) => {
    event.preventDefault();
    if (step !== "sending") onclose();
  }}
>
  <h2 id="logs-title" class="report__title">{words.logsTitle}</h2>
  {#if step === "sent"}
    <p class="report__line" role="status">{words.sent(reference)}</p>
    <div class="report__actions">
      <button class="button button--solid corner" type="button" onclick={onclose}>{words.close}</button>
    </div>
  {:else}
    <label class="report__label" for="logs-note">{words.logsWhat}</label>
    <textarea
      id="logs-note"
      class="field corner report__note"
      rows="4"
      maxlength="4000"
      placeholder={words.logsWhatHint}
      bind:value={note}
    ></textarea>
    <label class="report__label" for="logs-reply">{words.replyTo}</label>
    <input
      id="logs-reply"
      class="field corner"
      type="email"
      autocomplete="email"
      spellcheck="false"
      bind:value={replyTo}
    />
    <details class="report__details">
      <summary>{words.logsIncluded}</summary>
      {#if preview !== null}
        <p class="report__small">{words.logsFacts(preview.version, preview.windows_build)}</p>
        <pre class="report__log">{preview.log === "" ? words.logsEmpty : preview.log}</pre>
      {/if}
    </details>
    {#if failure !== null}
      <p class="report__small" role="status">{failure}</p>
    {/if}
    <div class="report__actions">
      <button class="button button--line corner" type="button" disabled={step === "sending"} onclick={onclose}>
        {words.cancel}
      </button>
      <button
        class="button button--solid corner"
        type="button"
        disabled={step === "sending" || note.trim() === ""}
        onclick={() => void send()}
      >
        {step === "sending" ? words.sending : words.send}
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
    margin-bottom: var(--s2);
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

  .report__line,
  .report__small {
    color: var(--fg-soft);
  }

  .report__small {
    font: var(--text-meta);
    user-select: text;
    -webkit-user-select: text;
  }

  .report__details {
    margin-top: var(--s2);
  }

  .report__details summary {
    cursor: pointer;
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  .report__log {
    max-height: 180px;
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
