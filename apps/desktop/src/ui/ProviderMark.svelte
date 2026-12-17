<!-- <wtl> project: orca | file: apps/desktop/src/ui/ProviderMark.svelte | author: watchthelight </wtl> -->
<!-- The mark of a music player as a disc of one quiet color, shown only to name the player. The
     outlines come from simple-icons 16.40.0 (CC0 1.0), TIDAL's scaled to sit inside a disc, and
     YouTube Music's from simple-icons 16.4.0. Qobuz's is drawn for Orca: a letter Q cut out of
     the disc. Apple Music's is drawn for Orca too, two joined notes cut out of the disc, and
     SoundCloud's five bars of a waveform; neither is the service's logo or uses any of it. The
     marks and names are trademarks of Spotify AB, of TIDAL Music AS, of Google LLC, of Xandrie
     SA, of Apple Inc. and of SoundCloud Global Limited and Co. KG (docs/LICENSING.md). -->
<script lang="ts" module>
  import type { Player } from "../lib/players";

  const outlines: Record<Player, string> = {
    spotify:
      "M12 0C5.4 0 0 5.4 0 12s5.4 12 12 12 12-5.4 12-12S18.66 0 12 0zm5.521 17.34c-.24.359-.66.48-1.021.24-2.82-1.74-6.36-2.101-10.561-1.141-.418.122-.779-.179-.899-.539-.12-.421.18-.78.54-.9 4.56-1.021 8.52-.6 11.64 1.32.42.18.479.659.301 1.02zm1.44-3.3c-.301.42-.841.6-1.262.3-3.239-1.98-8.159-2.58-11.939-1.38-.479.12-1.02-.12-1.14-.6-.12-.48.12-1.021.6-1.141C9.6 9.9 15 10.561 18.72 12.84c.361.181.54.78.241 1.2zm.12-3.36C15.24 8.4 8.82 8.16 5.16 9.301c-.6.179-1.2-.181-1.38-.721-.18-.601.18-1.2.72-1.381 4.26-1.26 11.28-1.02 15.721 1.621.539.3.719 1.02.419 1.56-.299.421-1.02.599-1.559.3z",
    tidal:
      "M12 0a12 12 0 1 0 0 24 12 12 0 0 0 0-24zM12.01 7.52L9.76 9.76 7.52 7.52 5.28 9.76 7.52 12l2.24-2.24L12.01 12l-2.24 2.24 2.24 2.24 2.24-2.24L12.01 12l2.24-2.24-2.24-2.24zM14.26 9.76l2.23-2.23L18.72 9.76l-2.23 2.23z",
    youtube_music:
      "M12 0C5.376 0 0 5.376 0 12s5.376 12 12 12 12-5.376 12-12S18.624 0 12 0zm0 19.104c-3.924 0-7.104-3.18-7.104-7.104S8.076 4.896 12 4.896s7.104 3.18 7.104 7.104-3.18 7.104-7.104 7.104zm0-13.332c-3.432 0-6.228 2.796-6.228 6.228S8.568 18.228 12 18.228s6.228-2.796 6.228-6.228S15.432 5.772 12 5.772zM9.684 15.54V8.46L15.816 12l-6.132 3.54z",
    qobuz:
      "M12 0a12 12 0 1 0 0 24 12 12 0 0 0 0-24zM17.438 15.74l2.482 2.482-1.698 1.698-2.482-2.482A6.6 6.6 0 1 1 17.438 15.74zM12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z",
    soundcloud:
      "M12 0a12 12 0 1 0 0 24 12 12 0 0 0 0-24zM5 9.5h1.8v5H5zM8 7.5h1.8v9H8zM11 5.5h1.8v13H11zM14 7.5h1.8v9H14zM17 9h1.8v6H17z",
    apple_music:
      "M12 0a12 12 0 1 0 0 24 12 12 0 0 0 0-24zM9.4 7.3L17.4 5.6V15A2.1 2.1 0 1 1 16.2 13.103V8.055L10.6 9.245V16.5A2.1 2.1 0 1 1 9.4 14.603z",
  };
</script>

<script lang="ts">
  let { player, size = 36 }: { player: Player; size?: number } = $props();
</script>

<svg class="provider provider--{player}" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
  <path fill-rule="evenodd" d={outlines[player]} />
</svg>

<style>
  .provider {
    flex: none;
  }

  .provider--spotify {
    fill: var(--spotify);
  }

  .provider--tidal {
    fill: var(--tidal);
  }

  .provider--youtube_music {
    fill: var(--youtube-music);
  }

  .provider--qobuz {
    fill: var(--qobuz);
  }

  .provider--soundcloud {
    fill: var(--soundcloud);
  }

  .provider--apple_music {
    fill: var(--apple-music);
  }

  @media (forced-colors: active) {
    .provider {
      fill: CanvasText;
    }
  }
</style>
