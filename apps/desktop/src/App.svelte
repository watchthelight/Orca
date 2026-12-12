<!-- <wtl> project: orca | file: apps/desktop/src/App.svelte | author: watchthelight </wtl> -->
<!-- The main window as it really is: the screens, filled with what the shell reports. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Frame from "./chrome/Frame.svelte";
  import type { AppInfo } from "./lib/info";
  import { choose, isPlayer, type Player, type PlayerStatus } from "./lib/players";
  import * as shell from "./lib/shell";
  import Home from "./screens/Home.svelte";
  import Settings from "./screens/Settings.svelte";
  import { players as playerWords } from "./strings/players";
  import { settings as settingsWords } from "./strings/settings";

  /** How often the players are looked for while the window is on screen. */
  const LOOK_EVERY_MS = 2500;
  /** The longest the window is held back for its first facts. */
  const FIRST_FACTS_MS = 600;
  /** Where the chosen player is kept until the session engine owns the settings. */
  const PICKED_KEY = "orca.player";

  let screen = $state<"home" | "settings">("home");
  let info = $state<AppInfo | null>(null);
  let infoNotice = $state<string | null>(null);
  let statuses = $state<PlayerStatus[] | null>(null);
  let notice = $state<string | null>(null);
  let picked = $state<Player | null>(stored());

  const selected = $derived(choose(statuses, picked));

  function stored(): Player | null {
    const value = localStorage.getItem(PICKED_KEY);
    return isPlayer(value) ? value : null;
  }

  function select(player: Player): void {
    picked = player;
    localStorage.setItem(PICKED_KEY, player);
  }

  async function look(): Promise<void> {
    try {
      statuses = await shell.playerStatus();
      notice = null;
    } catch (error) {
      statuses = null;
      notice = playerWords.unreadable(shell.reason(error));
    }
  }

  async function open(player: Player): Promise<void> {
    try {
      await shell.openPlayer(player);
      await look();
    } catch (error) {
      notice = playerWords.notOpened(playerWords.names[player], shell.reason(error));
    }
  }

  async function about(): Promise<void> {
    try {
      info = await shell.appInfo();
    } catch (error) {
      infoNotice = settingsWords.unreadable(shell.reason(error));
    }
  }

  onMount(() => {
    // The window is shown once this screen has its first facts, so it does not open half
    // filled. A shell that is slow to answer holds it back for a moment at most. The wait is
    // on answers, never on a frame: a hidden window is not given one.
    const first = Promise.allSettled([about(), look()]);
    const patience = new Promise((resolve) => setTimeout(resolve, FIRST_FACTS_MS));
    void Promise.race([first, patience]).then(() =>
      shell.interfaceReady().catch((error: unknown) => {
        console.error("could not tell the shell that the interface is ready", error);
      }),
    );

    // The players are looked for only while the window can be seen.
    let timer: ReturnType<typeof setInterval> | undefined;
    function watch(): void {
      clearInterval(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      void look();
      timer = setInterval(() => void look(), LOOK_EVERY_MS);
    }
    document.addEventListener("visibilitychange", watch);
    watch();
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", watch);
    };
  });
</script>

<Frame>
  {#if screen === "home"}
      <Home
        version={info?.version ?? null}
        {statuses}
        {selected}
        {notice}
        onselect={select}
        onopen={open}
        onsettings={() => (screen = "settings")}
      />
    {:else}
      <Settings
        {info}
        {infoNotice}
        {statuses}
        {selected}
        {notice}
        onselect={select}
        onopen={open}
        onback={() => (screen = "home")}
      />
  {/if}
</Frame>
