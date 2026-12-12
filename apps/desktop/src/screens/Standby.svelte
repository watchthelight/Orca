<!-- <wtl> project: orca | file: apps/desktop/src/screens/Standby.svelte | author: watchthelight </wtl> -->
<!-- The moments of a Pod that are one line and a way out: the connection is being made, the
     host has not answered yet, or the Pod is over. An ended Pod says why it ended. -->
<script lang="ts">
  import { matchDigits, type PodView } from "../lib/pod";
  import { home } from "../strings/home";
  import { pod as words } from "../strings/pod";

  let {
    view,
    onhome,
    onjoin,
  }: {
    /** Null while the shell is still putting the Pod together. */
    view: PodView | null;
    /** Leaves whatever there is and goes back to the start. Missing while that cannot be done. */
    onhome?: (() => void) | undefined;
    /** Goes back to the code field, after a try to join that failed. */
    onjoin?: (() => void) | undefined;
  } = $props();

  const over = $derived(view?.over ?? null);
  const reason = $derived.by(() => {
    if (over === null || view === null) return null;
    switch (over.kind) {
      case "left":
        return view.role === "host" ? words.over.endedByYou : words.over.left;
      case "ended":
        return view.role === "host" ? words.over.endedByYou : words.over.ended[over.reason];
      case "refused":
        return words.over.refused[over.reason] ?? words.over.refused.other;
      case "unreachable":
        return words.over.unreachable[over.reason] ?? words.over.unreachable.local;
      case "host_lost":
        return words.over.host_lost;
      case "unanswered":
        return words.over.unanswered;
      case "violation":
        return words.over.violation;
    }
  });
  const failedJoin = $derived(
    over !== null && (over.kind === "refused" || over.kind === "unreachable" || over.kind === "unanswered"),
  );
</script>

<div class="middle">
  <div class="middle__column standby" role="status">
    {#if view === null || view.stage === "connecting"}
      <p class="standby__line">{words.connecting}</p>
      {#if onhome !== undefined}
        <button class="button button--line corner standby__one" type="button" onclick={onhome}>
          {words.cancel}
        </button>
      {/if}
    {:else if view.stage === "waiting"}
      <p class="standby__line">{words.waitingForHost}</p>
      {#if view.match_number !== null}
        <p class="code">{matchDigits(view.match_number)}</p>
        <p class="note">{words.sameNumberAtHost}</p>
      {/if}
      {#if onhome !== undefined}
        <button class="button button--line corner standby__one" type="button" onclick={onhome}>
          {words.cancel}
        </button>
      {/if}
    {:else}
      <p class="standby__line standby__line--reason">{reason}</p>
      <div class="standby__actions">
        {#if failedJoin && onjoin !== undefined}
          <button class="button button--solid corner middle__action" type="button" onclick={onjoin}>
            {home.join}
          </button>
          <button class="button button--line corner middle__action" type="button" onclick={onhome}>
            {words.home}
          </button>
        {:else}
          <button class="button button--solid corner middle__action" type="button" onclick={onhome}>
            {words.home}
          </button>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .standby {
    justify-items: center;
    text-align: center;
  }

  .standby__line {
    font: var(--text-heading);
  }

  .standby__line--reason {
    font: var(--text-action);
    user-select: text;
    -webkit-user-select: text;
  }

  .standby__one {
    margin-top: var(--s2);
  }

  .standby__actions {
    width: 100%;
    display: grid;
    gap: var(--s3);
    margin-top: var(--s2);
  }
</style>
