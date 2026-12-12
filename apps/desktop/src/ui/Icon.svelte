<!-- <wtl> project: orca | file: apps/desktop/src/ui/Icon.svelte | author: watchthelight </wtl> -->
<!-- The interface's line icons: one 20 pixel grid, one stroke weight, drawn in the text color. -->
<script lang="ts" module>
  const shapes = {
    plus: "M10 4.5v11M4.5 10h11",
    "arrow-right": "M4.5 10h11M11 5.5l4.5 4.5-4.5 4.5",
    "arrow-left": "M15.5 10h-11M9 5.5 4.5 10 9 14.5",
    "chevron-down": "M5.5 8 10 12.5 14.5 8",
    check: "M4.5 10.5 8 14l7.5-8",
    settings:
      "M10 5.6a4.4 4.4 0 1 0 0 8.8 4.4 4.4 0 0 0 0-8.8zM10 3.1v2.5M10 14.4v2.5M3.1 10h2.5M14.4 10h2.5M13.11 6.89l1.77-1.77M5.12 14.88l1.77-1.77M13.11 13.11l1.77 1.77M5.12 5.12l1.77 1.77",
  } as const;

  export type IconName = keyof typeof shapes;
</script>

<script lang="ts">
  let { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<svg class="icon" viewBox="0 0 20 20" width={size} height={size} aria-hidden="true">
  <path d={shapes[name]} />
</svg>

<style>
  .icon {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
