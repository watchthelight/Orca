<!-- <wtl> project: orca | file: apps/desktop/src/screens/Name.svelte | author: watchthelight </wtl> -->
<!-- The name the other person sees. It is asked for once, before the first Pod, and can be
     changed in the settings. -->
<script lang="ts">
  import { soft } from "../lib/enter";
  import { onMount } from "svelte";
  import { MAX_NAME, nameFits } from "../lib/profile";
  import { pod as words } from "../strings/pod";
  import Icon from "../ui/Icon.svelte";

  let {
    name,
    ondone,
    onback,
  }: {
    name: string;
    ondone: (name: string) => void;
    onback: () => void;
  } = $props();

  let field = $state<HTMLInputElement | null>(null);
  // svelte-ignore state_referenced_locally
  let text = $state(name);

  const tooLong = $derived(Array.from(text.trim()).length > MAX_NAME);

  onMount(() => field?.focus());
</script>

<div class="middle">
  <form
    class="middle__column"
    transition:soft|global
    onsubmit={(event) => {
      event.preventDefault();
      if (nameFits(text)) ondone(text.trim());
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
      <h1 id="name-title" class="middle__title">{words.nameTitle}</h1>
    </header>
    <input
      class="field corner"
      type="text"
      spellcheck="false"
      autocomplete="off"
      aria-labelledby="name-title"
      aria-describedby="name-hint"
      bind:this={field}
      bind:value={text}
    />
    <p id="name-hint" class="note">{tooLong ? words.nameTooLong : words.nameHint}</p>
    <button class="button button--solid corner middle__action" type="submit" disabled={!nameFits(text)}>
      {words.nameContinue}
    </button>
  </form>
</div>
