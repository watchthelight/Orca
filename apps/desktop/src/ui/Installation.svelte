<!-- <wtl> project: orca | file: apps/desktop/src/ui/Installation.svelte | author: watchthelight </wtl> -->
<script lang="ts">
  import { onMount } from "svelte";
  import { onUpdateProgress } from "../lib/events";
  import {
    installationState,
    installOrca,
    reason,
    uninstallOrca,
    updateCheck,
    updateInstall,
    type InstallationState,
  } from "../lib/shell";
  import { settings as words } from "../strings/settings";
  import { pod } from "../strings/pod";
  import Icon from "./Icon.svelte";
  import Question from "./Question.svelte";

  let { footer = false }: { footer?: boolean } = $props();
  let installation = $state<InstallationState | null>(null);
  const installed = $derived(installation?.version ?? null);
  let busy = $state(false);
  let notice = $state<string | null>(null);
  let question = $state<"remove" | "update" | null>(null);
  let version = $state("");

  async function read(): Promise<void> {
    try {
      installation = await installationState();
    } catch (error) {
      installation = null;
      notice = reason(error);
    }
  }

  onMount(() => {
    if ("__TAURI_INTERNALS__" in window) void read();
  });

  async function check(): Promise<void> {
    busy = true;
    notice = words.checkingUpdates;
    try {
      const found = await updateCheck(true);
      installation = { version: found.current };
      if (found.latest === null) {
        notice = words.installedCurrent;
      } else if (!found.installable) {
        notice = words.updateNotInDebug;
      } else {
        notice = null;
        version = found.latest;
        question = "update";
      }
    } catch (error) {
      notice = words.updateCheckFailed(reason(error));
      await read();
    } finally {
      busy = false;
    }
  }

  async function change(action: "install" | "update" | "remove"): Promise<void> {
    if (busy) return;
    busy = true;
    question = null;
    let stop: (() => void) | undefined;
    try {
      if (action === "install") {
        notice = words.installingOrca;
        await installOrca();
      } else if (action === "remove") {
        notice = words.removingOrca;
        await uninstallOrca();
      } else {
        notice = words.installingUpdate(version);
        stop = await onUpdateProgress(({ step }) => (notice = words.updateStep[step]));
        await updateInstall(false, true);
      }
      // All successful changes close this window.
    } catch (error) {
      const failed = action === "install" ? words.installationFailed
        : action === "remove" ? words.removalFailed : words.updateFailed;
      notice = failed(reason(error));
      await read();
      busy = false;
    } finally {
      stop?.();
    }
  }
</script>

{#if installation !== null || notice !== null}
  <div class="installation" class:installation--footer={footer}>
    {#if installed !== null}
      <div class="installation__group" role="group" aria-label={words.installedCopy(installed)}>
        <span class="installation__label">{words.installedCopy(installed)}</span>
        <button class="button button--quiet corner" type="button" disabled={busy} onclick={() => void check()}>
          {words.checkUpdates}
        </button>
        <button class="button button--quiet corner" type="button" disabled={busy} onclick={() => (question = "remove")}>
          {words.uninstall}
        </button>
      </div>
    {:else if installation !== null}
      <button
        class="button corner"
        class:button--line={!footer}
        class:button--quiet={footer}
        type="button"
        disabled={busy}
        onclick={() => void change("install")}
      >
        <Icon name="update" size={18} />
        {words.installOrca}
      </button>
    {/if}
    {#if notice !== null}
      <p class="installation__notice" role="status">{notice}</p>
    {/if}
  </div>
{/if}

{#if question !== null}
  <Question
    title={question === "remove" ? words.uninstallTitle : words.updateInstalled}
    line={question === "remove" ? words.uninstallLine : words.updateInstalledLine(version)}
    confirm={question === "remove" ? words.uninstallOrca : words.updateTo(version)}
    cancel={pod.cancel}
    oncancel={() => (question = null)}
    onconfirm={() => { if (question !== null) void change(question); }}
  />
{/if}

<style>
  .installation {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--s2);
    margin-top: var(--s3);
  }

  .installation--footer {
    position: relative;
    margin-top: 0;
  }

  .installation__group {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: var(--s1);
  }

  .installation__label {
    font: var(--text-meta);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--fg-soft);
    padding-right: var(--s3);
    border-right: 1px solid var(--rule);
  }

  .installation__notice {
    flex-basis: 100%;
    text-align: center;
    font: var(--text-meta);
    color: var(--fg-soft);
    overflow-wrap: anywhere;
  }

  .installation--footer .installation__notice {
    position: absolute;
    bottom: calc(100% + var(--s1));
    width: 320px;
    max-height: 5em;
    overflow: auto;
  }
</style>
