<!-- <wtl> project: orca | file: apps/desktop/src/ui/Question.svelte | author: watchthelight </wtl> -->
<!-- A question that has to be answered before anything else: what is about to happen, the
     button that does it, and the one that does not. It is the browser's own modal dialog, so
     the keyboard stays inside it and Escape means no. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { dialogOut } from "../lib/enter";

  let {
    title,
    line,
    confirm,
    cancel,
    onconfirm,
    oncancel,
  }: {
    title: string;
    /** What the confirming button brings about. */
    line: string;
    confirm: string;
    cancel: string;
    onconfirm: () => void;
    oncancel: () => void;
  } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);

  onMount(() => {
    dialog?.showModal();
    return () => dialog?.close();
  });
</script>

<dialog
  class="question surface corner"
  out:dialogOut
  aria-labelledby="question-title"
  aria-describedby="question-line"
  bind:this={dialog}
  oncancel={(event) => {
    event.preventDefault();
    oncancel();
  }}
>
  <h2 id="question-title" class="question__title">{title}</h2>
  <p id="question-line" class="question__line">{line}</p>
  <div class="question__actions">
    <button class="button button--line corner" type="button" onclick={oncancel}>{cancel}</button>
    <button class="button button--solid corner" type="button" onclick={onconfirm}>{confirm}</button>
  </div>
</dialog>

<style>
  .question {
    width: 360px;
    max-width: calc(100% - 2 * var(--s6));
    margin: auto;
    padding: var(--s6);
  }

  .question::backdrop {
    background: rgb(30 22 18 / 0.3);
  }

  .question__title {
    font: var(--text-heading);
  }

  .question__line {
    margin-top: var(--s2);
    color: var(--fg-soft);
    /* A long name without spaces breaks rather than widening the dialog. */
    overflow-wrap: anywhere;
  }

  .question__actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--s2);
    margin-top: var(--s6);
  }
</style>
