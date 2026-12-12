<!-- <wtl> project: orca | file: apps/desktop/src/App.svelte | author: watchthelight </wtl> -->
<!-- The development screen. It says what this build can do and shows what was measured at this
     start. Every number on it comes from the shell, and every sentence from strings/. -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { parseAppInfo, type AppInfo } from "./lib/info";
  import { newer, parseSnapshot, timeline, type Moment, type Snapshot } from "./lib/startup";
  import { brand } from "./strings/brand";
  import { dev } from "./strings/dev";
  import { stageWords } from "./strings/startup";

  let info = $state<AppInfo | null>(null);
  let startup = $state<Snapshot | null>(null);
  let failure = $state<string | null>(null);

  function key(moment: Moment): string {
    return typeof moment.what === "string" ? moment.what : `stage:${moment.what.stage}`;
  }

  function label(moment: Moment): string {
    if (moment.what === "splash_painted") return dev.splashDrawn;
    if (moment.what === "revealed") return dev.mainShown;
    return stageWords(moment.what.stage).done;
  }

  function time(moment: Moment): string {
    if (moment.at_ms !== null) return dev.milliseconds(moment.at_ms);
    return moment.what === "splash_painted" ? dev.splashSilent : dev.notYet;
  }

  onMount(() => {
    let stop: (() => void) | undefined;
    let gone = false;

    async function load(): Promise<void> {
      const unlisten = await listen<unknown>("startup-progress", (event) => {
        const next = parseSnapshot(event.payload);
        if (next !== null) startup = newer(startup, next);
      });
      if (gone) {
        unlisten();
        return;
      }
      stop = unlisten;
      const answer = parseAppInfo(await invoke<unknown>("app_info"));
      if (answer === null) throw new Error(dev.badFacts);
      info = answer;
      startup = newer(startup, answer.startup);
    }

    load().catch((error: unknown) => {
      failure = error instanceof Error ? error.message : String(error);
    });

    return () => {
      gone = true;
      stop?.();
    };
  });
</script>

<main class="dev">
  <header>
    <h1>{brand.name}</h1>
    <p class="dev__build">
      {info ? dev.version(info.version, info.debug_build) : dev.versionUnknown}
    </p>
  </header>

  <section class="dev__card">
    <h2>{dev.whatTitle}</h2>
    <p>{dev.what}</p>
  </section>

  {#if failure}
    <section class="dev__card dev__card--error" role="alert">
      <h2>{dev.errorTitle}</h2>
      <p>{failure}</p>
    </section>
  {/if}

  {#if startup}
    <section class="dev__card">
      <h2>{dev.measuredTitle}</h2>
      <p class="dev__hint">{dev.measuredHint}</p>
      <dl>
        {#each timeline(startup) as moment (key(moment))}
          <dt>{label(moment)}</dt>
          <dd data-open={moment.at_ms === null ? "" : undefined}>{time(moment)}</dd>
        {/each}
      </dl>
    </section>
  {/if}

  {#if info}
    <section class="dev__card">
      <h2>{dev.buildTitle}</h2>
      <dl>
        <dt>{dev.runtime}</dt>
        <dd>{dev.runtimeVersion(info.webview)}</dd>
        <dt>{dev.protocol}</dt>
        <dd>{dev.protocolVersion(info.protocol, info.protocol_minor)}</dd>
      </dl>
    </section>
  {/if}

  <footer class="dev__foot">{brand.copyright}</footer>
</main>
