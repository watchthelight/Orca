<!-- <wtl> project: orca | file: apps/desktop/src/screens/Join.svelte | author: watchthelight </wtl> -->
<!-- Joining: one field for the Pod code or the invitation link the host sent. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { pod as words } from "../strings/pod";
  import Icon from "../ui/Icon.svelte";

  let {
    text = $bindable(),
    notice,
    busy,
    onjoin,
    onback,
  }: {
    /** What has been typed. It outlives the screen, so a failed try can be corrected. */
    text: string;
    /** Why the last try did not work, in words, or null. */
    notice: string | null;
    busy: boolean;
    onjoin: (invitation: string) => void;
    onback: () => void;
  } = $props();

  let field = $state<HTMLInputElement | null>(null);

  onMount(() => field?.focus());
</script>

<div class="middle">
  <form
    class="middle__column"
    onsubmit={(event) => {
      event.preventDefault();
      if (text.trim() !== "" && !busy) onjoin(text.trim());
    }}
  >
    <header class="middle__head">
      <button
        class="icon-button corner"
        type="button"
        aria-label={words.back}
        title={words.back}
        onclick={onback}
      >
        <Icon name="arrow-left" />
      </button>
      <h1 class="middle__title">{words.joinTitle}</h1>
    </header>
    <input
      class="field corner"
      type="text"
      spellcheck="false"
      autocomplete="off"
      autocapitalize="characters"
      aria-label={words.joinField}
      aria-describedby={notice === null ? undefined : "join-notice"}
      placeholder={words.joinField}
      bind:this={field}
      bind:value={text}
    />
    <p id="join-notice" class="note join__notice" class:join__notice--empty={notice === null} role="status">
      {notice ?? ""}
    </p>
    <button
      class="button button--solid corner middle__action"
      type="submit"
      disabled={text.trim() === "" || busy}
    >
      {busy ? words.connecting : words.join}
    </button>
  </form>
</div>

<style>
  .join__notice {
    color: var(--fg);
    user-select: text;
    -webkit-user-select: text;
  }
  /* Kept in the page while empty, so a screen reader announces the words when they come. */
  .join__notice--empty {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
