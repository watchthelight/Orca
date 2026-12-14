<!-- <wtl> project: orca | file: apps/desktop/src/chrome/Stars.svelte | author: watchthelight </wtl> -->
<!-- The stars behind the window at night (docs/design/live-sky.md). The live sky says how far
     they are out, 0 to 1, in `--stars` (lib/sky.ts): nothing until the sky is all but black, then
     the bright ones first and the faint ones last. They stand still. A cover that lights the
     window lies over them. -->
<script lang="ts">
  import { STAR_RISE, STARS } from "../lib/stars";
</script>

<svg class="stars" aria-hidden="true" style:--rise={STAR_RISE}>
  {#each STARS as star, index (index)}
    <circle cx="{star.x}%" cy="{star.y}%" r={star.r} style:--from={star.from} style:--peak={star.peak} />
  {/each}
</svg>

<style>
  .stars {
    /* Not inherited (styles/tokens.css): taken from the frame by name, and by every star. */
    --stars: inherit;
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    fill: var(--fg);
  }

  .stars > circle {
    --stars: inherit;
    opacity: calc(clamp(0, (var(--stars) - var(--from)) / var(--rise), 1) * var(--peak));
  }

  @media (forced-colors: active) {
    .stars {
      display: none;
    }
  }
</style>
