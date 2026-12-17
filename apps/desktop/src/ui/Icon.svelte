<!-- <wtl> project: orca | file: apps/desktop/src/ui/Icon.svelte | author: watchthelight </wtl> -->
<!-- The interface's icons: one 20 pixel grid and one stroke weight, drawn in the text color.
     The transport's shapes are filled, as they are on every player. -->
<script lang="ts" module>
  interface Shape {
    /** Drawn as a line. */
    line?: string;
    /** Drawn as a filled area. */
    area?: string;
  }

  const shapes = {
    plus: { line: "M10 4.5v11M4.5 10h11" },
    people: {
      line: "M7.5 9a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM3 16c0-2.5 2-4.5 4.5-4.5S12 13.5 12 16M13 4.2a2.5 2.5 0 0 1 0 4.6M14.5 11.8c1.5.6 2.5 2.2 2.5 4.2",
    },
    heart: { line: "M10 16s-6-3.6-6-8a3.2 3.2 0 0 1 6-1.6A3.2 3.2 0 0 1 16 8c0 4.4-6 8-6 8z" },
    "heart-on": { area: "M10 16s-6-3.6-6-8a3.2 3.2 0 0 1 6-1.6A3.2 3.2 0 0 1 16 8c0 4.4-6 8-6 8z" },
    // The reactions (Orca 2.1): love is the heart above.
    fire: { line: "M10 16.5c-3 0-5-2-5-4.8 0-2.6 2-4 2.6-6.7 1.6 1 2.4 2.5 2.4 4 .9-.6 1.4-1.6 1.5-2.8 2 1.4 3.5 3.4 3.5 5.6 0 2.7-2 4.7-5 4.7z" },
    laugh: { line: "M10 16.5a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM7 8.5h.01M13 8.5h.01M6.8 11.2c.7 1.6 1.9 2.4 3.2 2.4s2.5-.8 3.2-2.4z" },
    wow: { line: "M10 3.5l1.9 4 4.3.5-3.2 2.9.9 4.3L10 13l-3.9 2.2.9-4.3-3.2-2.9 4.3-.5z" },
    "arrow-right": { line: "M4.5 10h11M11 5.5l4.5 4.5-4.5 4.5" },
    "arrow-left": { line: "M15.5 10h-11M9 5.5 4.5 10 9 14.5" },
    "chevron-down": { line: "M5.5 8 10 12.5 14.5 8" },
    "chevron-right": { line: "M8 5.5 12.5 10 8 14.5" },
    // Pod chat (2.1): a speech mark, and the arrow that sends.
    chat: { line: "M4.5 5.5h11a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H9l-3.5 2.5v-2.5h-1a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1z" },
    send: { line: "M4 10h10.5M10.5 5.5 15 10l-4.5 4.5" },
    check: { line: "M4.5 10.5 8 14l7.5-8" },
    update: { line: "M10 3.5v9M6 8.5l4 4 4-4M4.5 16h11" },
    x: { line: "M5.5 5.5l9 9M14.5 5.5l-9 9" },
    settings: {
      line: "M10 5.6a4.4 4.4 0 1 0 0 8.8 4.4 4.4 0 0 0 0-8.8zM10 3.1v2.5M10 14.4v2.5M3.1 10h2.5M14.4 10h2.5M13.11 6.89l1.77-1.77M5.12 14.88l1.77-1.77M13.11 13.11l1.77 1.77M5.12 5.12l1.77 1.77",
    },
    search: { line: "M9 4.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9zM12.3 12.3l3.7 3.7" },
    link: {
      line: "M8.6 11.4a3 3 0 0 0 4.2 0l2.2-2.2a3 3 0 0 0-4.2-4.2l-.9.9M11.4 8.6a3 3 0 0 0-4.2 0L5 10.8A3 3 0 0 0 9.2 15l.9-.9",
    },
    grip: { line: "M5 7h10M5 10h10M5 13h10" },
    queue: { line: "M4 6h12M4 10h12M4 14h7" },
    phone: { line: "M7.5 3.5h5a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1zM9 14.5h2" },
    top: { line: "M5 4.5h10M10 16V8M6.5 11.5 10 8l3.5 3.5" },
    bars: { line: "M6 9v6M10 5v10M14 10.5V15" },
    play: { area: "M7 4.2v11.6a.6.6 0 0 0 .92.5l9.1-5.8a.6.6 0 0 0 0-1L7.92 3.7A.6.6 0 0 0 7 4.2z" },
    pause: { area: "M5.8 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6H5.8a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6zM11.6 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6h-2.6a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6z" },
    next: { area: "M4.5 5.2v9.6a.5.5 0 0 0 .78.42l7.2-4.8a.5.5 0 0 0 0-.84l-7.2-4.8a.5.5 0 0 0-.78.42z", line: "M15 5v10" },
    previous: { area: "M15.5 5.2v9.6a.5.5 0 0 1-.78.42l-7.2-4.8a.5.5 0 0 1 0-.84l7.2-4.8a.5.5 0 0 1 .78.42z", line: "M5 5v10" },
    shuffle: {
      line: "M3.5 6.5h2.2a4 4 0 0 1 3.4 1.9l1.8 3.2a4 4 0 0 0 3.4 1.9h2.2M14.5 4.5l2 2-2 2M14.5 11.5l2 2-2 2M3.5 13.5h2.2a4 4 0 0 0 2.4-.8M16.5 6.5h-2.2a4 4 0 0 0-2.4.8",
    },
    // Balance (Orca 3.0): scales, for equal turns in the queue.
    balance: { line: "M10 4v11.5M6.5 16h7M4 6.5h12M4 6.5 2.2 11h3.6zM16 6.5 14.2 11h3.6z" },
    repeat: {
      line: "M4.5 9.5V8A2.5 2.5 0 0 1 7 5.5h8.5M13.5 3.5l2 2-2 2M15.5 10.5V12a2.5 2.5 0 0 1-2.5 2.5H4.5M6.5 12.5l-2 2 2 2",
    },
    "repeat-one": {
      line: "M4.5 9.5V8A2.5 2.5 0 0 1 7 5.5h8.5M13.5 3.5l2 2-2 2M15.5 10.5V12a2.5 2.5 0 0 1-2.5 2.5H4.5M6.5 12.5l-2 2 2 2M9.3 8.9l1-.7v3.8",
    },
    volume: { line: "M3.5 8v4h2.7l3.8 3.2V4.8L6.2 8zM13 7.3a3.6 3.6 0 0 1 0 5.4M15.2 5.3a6.4 6.4 0 0 1 0 9.4" },
    // The same speaker with its sound crossed out.
    muted: { line: "M3.5 8v4h2.7l3.8 3.2V4.8L6.2 8zM12.5 7.5l5 5M17.5 7.5l-5 5" },
    // A window with a small one in its corner, and the way back out to the full one.
    compact: {
      line: "M16.5 8.5V6a1.5 1.5 0 0 0-1.5-1.5H5A1.5 1.5 0 0 0 3.5 6v8A1.5 1.5 0 0 0 5 15.5h3",
      area: "M11.3 11h4.9a.8.8 0 0 1 .8.8v3.4a.8.8 0 0 1-.8.8h-4.9a.8.8 0 0 1-.8-.8v-3.4a.8.8 0 0 1 .8-.8z",
    },
    expand: { line: "M11.5 4.5h4v4M15.5 4.5 11 9M8.5 15.5h-4v-4M4.5 15.5 9 11" },
    // The window's own controls, drawn like every other mark here.
    minimize: { line: "M5.5 10h9" },
    maximize: { line: "M6.5 5.5h7a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1z" },
    restore: {
      line: "M6 8h5.5a.5.5 0 0 1 .5.5V14a.5.5 0 0 1-.5.5H6a.5.5 0 0 1-.5-.5V8.500a.5.5 0 0 1 .5-.5zM8 8V6a.5.5 0 0 1 .5-.5H14a.5.5 0 0 1 .5.5v5.5a.5.5 0 0 1-.5.5h-2",
    },
    // A record in its sleeve: the cover as the light behind the window.
    cover: {
      line: "M5.5 4.5h9a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1zM10 7.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z",
    },
    pin: { line: "M7 3.5h6M8 3.5v4.3l-2.2 3.2h8.4L12 7.8V3.5M10 11v5.5" },
    "pin-on": { area: "M6.6 2.75h6.8a.75.75 0 0 1 0 1.5h-.65v3.32l2.07 3a.75.75 0 0 1-.62 1.18H5.8a.75.75 0 0 1-.62-1.18l2.07-3V4.25H6.6a.75.75 0 0 1 0-1.5z", line: "M10 11.5v5" },
    // Synced lyrics (3.0): a microphone. Used by the native interface; the table is shared.
    lyrics: { line: "M10 3.5a2 2 0 0 1 2 2v3.5a2 2 0 0 1-4 0V5.5a2 2 0 0 1 2-2zM6 9.5a4 4 0 0 0 8 0M10 13.5v3M7.5 16.5h5" },
  } as const satisfies Record<string, Shape>;

  export type IconName = keyof typeof shapes;
</script>

<script lang="ts">
  let { name, size = 20 }: { name: IconName; size?: number } = $props();

  const shape = $derived<Shape>(shapes[name]);
</script>

<svg class="icon" viewBox="0 0 20 20" width={size} height={size} aria-hidden="true">
  {#if shape.area !== undefined}<path class="icon__area" d={shape.area} />{/if}
  {#if shape.line !== undefined}<path d={shape.line} />{/if}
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

  .icon__area {
    fill: currentColor;
    stroke: none;
  }
</style>
