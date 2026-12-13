<!-- <wtl> project: orca | file: apps/desktop/src/pod/Faces.svelte | author: watchthelight </wtl> -->
<!-- The host's way between the invitation and the player. It sits in the title bar beside the
     window controls, and a guest has none. With both guest seats taken there is nobody to invite,
     and the control says so. -->
<script lang="ts">
  import type { PodView } from "../lib/pod";
  import { pod as words } from "../strings/pod";

  let {
    view,
    face = $bindable(),
  }: {
    view: PodView;
    face: "invite" | "player";
  } = $props();

  const full = $derived(view.guests.length >= 2);
</script>

{#if view.role === "host" && view.stage !== "over"}
  {#if face === "invite"}
    <button class="button button--quiet corner" type="button" onclick={() => (face = "player")}>
      {words.queue}
    </button>
  {:else}
    <button
      class="button button--quiet corner"
      type="button"
      aria-disabled={full}
      title={full ? words.podIsFull : undefined}
      onclick={() => {
        if (!full) face = "invite";
      }}
    >
      {words.invite}
    </button>
  {/if}
{/if}
