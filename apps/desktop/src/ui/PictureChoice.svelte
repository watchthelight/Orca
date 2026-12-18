<!-- <wtl> project: orca | file: apps/desktop/src/ui/PictureChoice.svelte | author: watchthelight </wtl> -->
<!-- Which picture stands for the listener: the profile picture of a music account they are
     signed in to, or their color. With both services signed in, they pick one. The picture is
     fetched only when a button asks for it. Every service has its sign-in button; one this
     build cannot sign in to is disabled and says why. In the intro the whole of it is centered,
     and the buttons in a row are of one width, so the space between them is on the middle.
     Discord's picture is one more choice, off until picked: connecting signs in to Discord in
     the browser (scope `identify` only) and takes the picture; Refresh takes it again. When
     Discord or the network fails, or the sign-in is gone, the last picture stays and the reason
     is said beside the button. `only` shows the music services or Discord alone, for the
     intro's two pages. -->
<script lang="ts" module>
  import type { Account, AccountDesk } from "../lib/accounts";
  import { keep, known } from "../lib/known";
  import { avatarGet, discordAccount, type AvatarSource, type DiscordAccount } from "../lib/shell";

  /** What the choices show, read in one go. */
  interface Shown {
    accounts: Account[];
    discord: DiscordAccount | null;
    saved: { source: AvatarSource | null; bytes: Uint8Array } | null;
  }

  const read = (desk: AccountDesk): Promise<Shown> =>
    keep("picture", async () => {
      const [discord, accounts, saved] = await Promise.all([
        discordAccount().catch(() => null),
        desk.list().catch(() => []),
        avatarGet().catch(() => null),
      ]);
      return { accounts, discord, saved };
    });

  /** Reads what the choices show ahead of the first time they are on show (App.svelte). */
  export function warmPicture(desk: AccountDesk): Promise<unknown> {
    return read(desk).catch(() => null);
  }

  /** Whether the choices can stand complete in their first frame. */
  export function pictureKnown(): boolean {
    return known<Shown>("picture") !== undefined;
  }
</script>

<script lang="ts">
  import { pictureAddress, shrink } from "../lib/picture";
  import type { Player } from "../lib/players";
  import {
    accountPicture,
    avatarClear,
    avatarSave,
    discordPicture,
    discordSignIn,
    discordSignOut,
    reason,
  } from "../lib/shell";
  import { signInFailure } from "../lib/accounts";
  import Confirm from "./Confirm.svelte";
  import { confirm as felt } from "../strings/confirm";
  import { players as playerWords } from "../strings/players";
  import { picture as words } from "../strings/picture";
  import Avatar from "./Avatar.svelte";

  let {
    desk,
    name,
    hue,
    onchanged,
    onready,
    centered = false,
    only = "all",
  }: {
    /** The first reading is in: the choices stand as they will. */
    onready?: (() => void) | undefined;
    /** Which choices show: all of them (Settings), the music services or Discord alone. */
    only?: "all" | "music" | "discord";
    desk: AccountDesk;
    name: string;
    hue: number;
    /** The kept picture changed: its bytes, or null for the color. */
    onchanged?: ((bytes: Uint8Array | null) => void) | undefined;
    /** Everything on the middle line, as the intro's pages are. */
    centered?: boolean;
  } = $props();

  /** What the last reading found, by this or an earlier time the choices were on show. */
  const first = known<Shown>("picture");
  const shownOf = (saved: Shown["saved"]): { source: AvatarSource | null; address: string } | null =>
    saved === null ? null : { source: saved.source, address: pictureAddress(saved.bytes) };
  let accounts = $state<Account[]>(first?.accounts ?? []);
  let current = $state<{ source: AvatarSource | null; address: string } | null>(shownOf(first?.saved ?? null));
  /** The first reading is in. Until then nothing of the choices shows: they came one after
   * the other and pushed what stood under them down. */
  let ready = $state(first !== undefined);
  let busy = $state<Player | "color" | null>(null);
  let notice = $state<string | null>(null);

  let discord = $state<DiscordAccount | null>(first?.discord ?? null);
  let discordBusy = $state<"connect" | "refresh" | "out" | null>(null);
  /** Beside the Discord buttons: what the last press came to. */
  let discordNotice = $state<{ text: string; problem: boolean } | null>(null);
  let felt_ = $state(0);

  async function refresh(): Promise<void> {
    const now = await read(desk);
    discord = now.discord;
    accounts = now.accounts;
    current = shownOf(now.saved);
    if (!ready) {
      ready = true;
      onready?.();
    }
  }

  $effect(() => {
    void refresh();
  });

  /** The services a picture can be taken from. YouTube Music's, Qobuz's, Apple Music's and SoundCloud's
   * windows give Orca none. */
  type PictureService = Exclude<Player, "youtube_music" | "qobuz" | "apple_music" | "soundcloud">;

  async function use(player: PictureService): Promise<void> {
    busy = player;
    notice = null;
    try {
      const bytes = await shrink(await accountPicture(player));
      await avatarSave(player, bytes);
      current = { source: player, address: pictureAddress(bytes) };
      onchanged?.(bytes);
    } catch (error) {
      notice = words.failed(playerWords.names[player], reason(error));
    } finally {
      busy = null;
    }
  }

  /** Takes the Discord picture and keeps it, as a music service's picture is kept. */
  async function takeDiscord(again: boolean): Promise<void> {
    const bytes = await shrink(await discordPicture());
    await avatarSave("discord", bytes);
    current = { source: "discord", address: pictureAddress(bytes) };
    onchanged?.(bytes);
    discordNotice = again ? { text: words.discordRefreshed, problem: false } : null;
    felt_ += 1;
  }

  /** Connect (signing in first when needed) or Refresh: one press. A failure keeps the picture. */
  async function useDiscord(again: boolean): Promise<void> {
    discordBusy = again ? "refresh" : "connect";
    discordNotice = null;
    try {
      if (!(discord?.signed_in ?? false)) {
        try {
          await discordSignIn();
        } catch (error) {
          const failure = signInFailure(error);
          throw failure.kind === "failed" ? `network: ${failure.detail}` : failure.kind;
        } finally {
          discord = await discordAccount().catch(() => discord);
        }
      }
      await takeDiscord(again);
    } catch (error) {
      const why = typeof error === "string" ? error : reason(error);
      discordNotice = { text: `${words.failed("Discord", why)} ${current?.source === "discord" ? words.discordKept : ""}`.trim(), problem: true };
    } finally {
      discordBusy = null;
      discord = await discordAccount().catch(() => discord);
    }
  }

  async function leaveDiscord(): Promise<void> {
    discordBusy = "out";
    discordNotice = null;
    try {
      await discordSignOut();
      discordNotice = { text: words.discordKept, problem: false };
    } catch (error) {
      discordNotice = { text: reason(error), problem: true };
    } finally {
      discordBusy = null;
      discord = await discordAccount().catch(() => discord);
    }
  }

  const fromDiscord = $derived(current?.source === "discord");
  const sourceName = (source: AvatarSource): string => (source === "discord" ? "Discord" : playerWords.names[source]);

  async function color(): Promise<void> {
    busy = "color";
    notice = null;
    try {
      await avatarClear();
      current = null;
      onchanged?.(null);
    } catch (error) {
      notice = reason(error);
    } finally {
      busy = null;
    }
  }

  async function signIn(player: Player): Promise<void> {
    notice = null;
    try {
      await desk.signIn(player);
    } catch {
      // The sign-in section in Settings says what went wrong; here the list is read again.
    }
    await refresh();
  }

  const pictured = $derived(
    accounts.filter(
      (account): account is typeof account & { player: PictureService } =>
        account.player !== "youtube_music" && account.player !== "qobuz" && account.player !== "apple_music" && account.player !== "soundcloud",
    ),
  );
  const signedIn = $derived(pictured.filter((account) => account.signedIn));
  const signable = $derived(pictured.filter((account) => !account.signedIn));
  const missing = $derived(
    signable.filter((account) => !account.available).map((account) => playerWords.names[account.player]),
  );
</script>

<div class="picture" class:picture--centered={centered} class:picture--waiting={!ready}>
  <div class="picture__now">
    <Avatar name={name === "" ? "?" : name} {hue} picture={current?.address ?? null} size={56} />
    <span class="picture__line">
      {current === null
        ? words.usingColor
        : current.source === null
          ? words.usingPicture
          : words.usingFrom(sourceName(current.source))}
    </span>
  </div>
  {#if only !== "discord" && signedIn.length === 0}
    <p class="picture__small">{words.signInFirst}</p>
  {/if}
  <!-- The ways to a picture, one stack of buttons of one width: the widest one's. -->
  <div class="picture__choices">
    {#if only !== "discord"}
      {#each signedIn as account (account.player)}
        <button
          class="button button--line corner"
          type="button"
          disabled={busy !== null}
          onclick={() => void use(account.player)}
        >
          {busy === account.player ? words.fetching : words.useFrom(playerWords.names[account.player])}
        </button>
      {/each}
      {#if signedIn.length === 0}
        {#each signable as account (account.player)}
          <button
            class="button button--line corner"
            type="button"
            disabled={!account.available}
            title={account.available ? undefined : words.notInBuild(playerWords.names[account.player])}
            onclick={() => void signIn(account.player)}
          >
            {words.signIn(playerWords.names[account.player])}
          </button>
        {/each}
      {/if}
    {/if}
    {#if only !== "music" && discord !== null}
      <!-- Discord: off until picked. A copy without Orca's Discord app says why. -->
      {#if fromDiscord}
        <button class="button button--line corner" type="button" disabled={discordBusy !== null} onclick={() => void useDiscord(true)}>
          {discordBusy === "refresh" ? words.fetching : words.discordRefresh}
        </button>
      {:else}
        <button
          class="button button--line corner"
          type="button"
          disabled={!discord.available || discordBusy !== null || busy !== null}
          title={discord.available ? undefined : words.notInBuild("Discord")}
          onclick={() => void useDiscord(false)}
        >
          {discordBusy === "connect"
            ? discord.signed_in ? words.fetching : words.discordWaiting
            : discord.signed_in ? words.discordUse : only === "discord" ? words.discordConnect : words.discordUse}
        </button>
      {/if}
    {/if}
    <!-- Beside the stack, out of its flow, so the buttons keep their line. -->
    <span class="picture__felt"><Confirm said={felt_ > 0 ? felt.saved : null} stamp={felt_} /></span>
  </div>
  <!-- The quiet ways back, on their own line under the buttons. -->
  {#if (current !== null && only !== "discord") || (only !== "music" && discord?.signed_in)}
    <div class="picture__quiet">
      {#if current !== null && only !== "discord"}
        <button class="button button--quiet corner" type="button" disabled={busy !== null} onclick={() => void color()}>
          {words.useColor}
        </button>
      {/if}
      {#if only !== "music" && discord?.signed_in}
        <button class="button button--quiet corner" type="button" disabled={discordBusy !== null} onclick={() => void leaveDiscord()}>
          {words.discordSignOut}
        </button>
      {/if}
    </div>
  {/if}
  {#if only !== "discord" && signedIn.length === 0 && missing.length > 0}
    <p class="picture__small">{words.notInBuild(missing.join(" and "))}</p>
  {/if}
  {#if only !== "music" && discord !== null}
    {#if discordNotice !== null}
      <p class="picture__small" class:picture__problem={discordNotice.problem} role="status">{discordNotice.text}</p>
    {/if}
    {#if !discord.available}
      <p class="picture__small">{words.notInBuild("Discord")}</p>
    {:else if fromDiscord}
      <p class="picture__small">{words.discordAgain}</p>
    {:else if !discord.signed_in}
      <p class="picture__small">{words.discordWhat}</p>
    {/if}
  {/if}
  {#if notice !== null}
    <p class="picture__small" role="status">{notice}</p>
  {/if}
</div>

<style>
  /* Until the first reading is in, the choices take their place and are not seen. They then
     come in as one, over the time of a change of state. */
  .picture {
    transition: opacity var(--t-state) linear;
  }

  .picture--waiting {
    visibility: hidden;
    opacity: 0;
    transition: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .picture {
      transition: none;
    }
  }

  .picture {
    display: grid;
    gap: var(--s3);
  }

  .picture__now {
    display: flex;
    align-items: center;
    gap: var(--s3);
  }

  .picture__problem {
    color: var(--fg);
  }

  .picture__line {
    color: var(--fg-soft);
  }

  /* One stack, every button as wide as the widest, with the buttons' own padding. */
  .picture__choices {
    position: relative;
    display: grid;
    grid-auto-flow: row;
    width: max-content;
    max-width: 100%;
    gap: var(--s2);
  }

  .picture__choices > :global(.button) {
    justify-content: center;
  }

  .picture__quiet {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s2);
    margin-top: calc(-1 * var(--s1));
  }

  .picture__felt {
    position: absolute;
    left: calc(100% + var(--s2));
    top: 50%;
    translate: 0 -50%;
  }

  .picture__small {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  /* Centered: the picture and its line, the words, the stack of buttons and the quiet line
     under it all stand on the middle line. */
  .picture--centered {
    justify-items: center;
    text-align: center;
  }

  .picture--centered .picture__quiet {
    justify-content: center;
  }
</style>
