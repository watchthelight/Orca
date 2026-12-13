<!-- <wtl> project: orca | file: apps/desktop/src/ui/PictureChoice.svelte | author: watchthelight </wtl> -->
<!-- Which picture stands for the listener: the profile picture of a music account they are
     signed in to, or their color. With both services signed in, they pick one. The picture is
     fetched only when a button asks for it. -->
<script lang="ts">
  import type { Account, AccountDesk } from "../lib/accounts";
  import { pictureAddress, shrink } from "../lib/picture";
  import type { Player } from "../lib/players";
  import { accountPicture, avatarClear, avatarGet, avatarSave, reason, type AvatarSource } from "../lib/shell";
  import { players as playerWords } from "../strings/players";
  import { picture as words } from "../strings/picture";
  import Avatar from "./Avatar.svelte";

  let {
    desk,
    name,
    hue,
    onchanged,
  }: {
    desk: AccountDesk;
    name: string;
    hue: number;
    /** The kept picture changed: its bytes, or null for the color. */
    onchanged?: ((bytes: Uint8Array | null) => void) | undefined;
  } = $props();

  let accounts = $state<Account[]>([]);
  let current = $state<{ source: AvatarSource | null; address: string } | null>(null);
  let busy = $state<Player | "color" | null>(null);
  let notice = $state<string | null>(null);

  async function refresh(): Promise<void> {
    accounts = await desk.list().catch(() => []);
    const saved = await avatarGet().catch(() => null);
    current = saved === null ? null : { source: saved.source, address: pictureAddress(saved.bytes) };
  }

  $effect(() => {
    void refresh();
  });

  async function use(player: Player): Promise<void> {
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

  const signedIn = $derived(accounts.filter((account) => account.signedIn));
  const signable = $derived(accounts.filter((account) => account.available && !account.signedIn));
</script>

<div class="picture">
  <div class="picture__now">
    <Avatar name={name === "" ? "?" : name} {hue} picture={current?.address ?? null} size={56} />
    <span class="picture__line">
      {current === null
        ? words.usingColor
        : current.source === null
          ? words.usingPicture
          : words.usingFrom(playerWords.names[current.source])}
    </span>
  </div>
  <div class="picture__choices">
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
    {#if current !== null}
      <button class="button button--quiet corner" type="button" disabled={busy !== null} onclick={() => void color()}>
        {words.useColor}
      </button>
    {/if}
  </div>
  {#if signedIn.length === 0}
    <p class="picture__small">{words.signInFirst}</p>
    <div class="picture__choices">
      {#each signable as account (account.player)}
        <button class="button button--line corner" type="button" onclick={() => void signIn(account.player)}>
          {words.signIn(playerWords.names[account.player])}
        </button>
      {/each}
    </div>
  {/if}
  {#if notice !== null}
    <p class="picture__small" role="status">{notice}</p>
  {/if}
</div>

<style>
  .picture {
    display: grid;
    gap: var(--s3);
  }

  .picture__now {
    display: flex;
    align-items: center;
    gap: var(--s3);
  }

  .picture__line {
    color: var(--fg-soft);
  }

  .picture__choices {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s2);
  }

  .picture__small {
    font: var(--text-meta);
    color: var(--fg-soft);
  }
</style>
