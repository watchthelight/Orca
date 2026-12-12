<!-- <wtl> project: orca | file: apps/desktop/src/lab/Lab.svelte | author: watchthelight </wtl> -->
<!-- The design laboratory: one screen in one state, filled with made-up data, so that its look
     can be judged on the real window before the engine behind it exists. Nothing here is
     measured and nothing here is in a built page. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Frame from "../chrome/Frame.svelte";
  import type { Player, PlayerStatus } from "../lib/players";
  import * as shell from "../lib/shell";
  import Home from "../screens/Home.svelte";
  import Settings from "../screens/Settings.svelte";
  import { build, connected } from "./fixtures";
  import Support from "./Support.svelte";

  let { state: name }: { state: string } = $props();

  let statuses = $state<PlayerStatus[]>(connected);
  let selected = $state<Player>("spotify");
  let screen = $state(untrack(() => name));

  function nothing(): void {}

  onMount(() => {
    if (name === "home-tidal") selected = "tidal";
    if (name === "home-closed") {
      statuses = [
        { player: "spotify", presence: "not_running" },
        { player: "tidal", presence: "running" },
      ];
    }
    // The player menu, open, so that it can be looked at without a hand on the mouse.
    if (name === "home-menu") document.getElementById("player-menu")?.showPopover();
    // The shell shows the window once the interface reports in. A browser has no shell.
    if ("__TAURI_INTERNALS__" in window) void shell.interfaceReady();
  });
</script>

<Frame>
  {#if screen === "support"}
    <Support />
  {:else if screen === "settings"}
    <Settings
      info={build}
      infoNotice={null}
      {statuses}
      {selected}
      notice={null}
      onselect={(player) => (selected = player)}
      onopen={nothing}
      onback={() => (screen = "home")}
    />
  {:else}
    <Home
      version={build.version}
      {statuses}
      {selected}
      notice={null}
      onselect={(player) => (selected = player)}
      onopen={nothing}
      onsettings={() => (screen = "settings")}
      oncreate={nothing}
      onjoin={nothing}
    />
  {/if}
</Frame>
