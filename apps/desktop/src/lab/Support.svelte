<!-- <wtl> project: orca | file: apps/desktop/src/lab/Support.svelte | author: watchthelight </wtl> -->
<!-- What the window this page runs in can draw. Every answer comes from the engine's own
     CSS.supports or from a property it reports, read when the page opens. Two blocks at the
     bottom show the corner primitive beside a plain rounded corner of the same design radius. -->
<script lang="ts">
  type Row = { what: string; answer: string };

  function css(property: string, value: string): string {
    return CSS.supports(property, value) ? "yes" : "no";
  }

  const engine = /Edg\/([\d.]+)/.exec(navigator.userAgent)?.[1] ?? /Chrome\/([\d.]+)/.exec(navigator.userAgent)?.[1];

  const rows: Row[] = [
    { what: "Engine", answer: engine ?? "not stated" },
    { what: "Device pixel ratio", answer: String(window.devicePixelRatio) },
    { what: "corner-shape: superellipse(1.7)", answer: css("corner-shape", "superellipse(1.7)") },
    { what: "corner-shape: squircle", answer: css("corner-shape", "squircle") },
    { what: "anchor-name, position-anchor", answer: css("position-anchor", "--a") },
    { what: "popover attribute", answer: "popover" in HTMLElement.prototype ? "yes" : "no" },
    { what: "@property", answer: "registerProperty" in CSS ? "yes" : "no" },
    { what: "linear-gradient(in oklab, ...)", answer: css("background-image", "linear-gradient(in oklab, red, blue)") },
    { what: "mask shorthand", answer: css("mask", "linear-gradient(red, blue) center / contain no-repeat") },
    { what: "backdrop-filter: blur()", answer: css("backdrop-filter", "blur(16px)") },
    { what: "container-type: size, cqw", answer: css("container-type", "size") === "yes" ? css("width", "1cqw") : "no" },
    { what: "font-variation-settings", answer: css("font-variation-settings", '"opsz" 20') },
    {
      what: "prefers-reduced-motion: reduce",
      answer: window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "on" : "off",
    },
  ];
</script>

<div class="support">
  <dl class="support__rows">
    {#each rows as row (row.what)}
      <dt>{row.what}</dt>
      <dd>{row.answer}</dd>
    {/each}
  </dl>
  <div class="support__corners">
    <figure>
      <div class="support__block corner"></div>
      <figcaption>.corner, design radius 40</figcaption>
    </figure>
    <figure>
      <div class="support__block support__block--round"></div>
      <figcaption>border-radius 40</figcaption>
    </figure>
  </div>
</div>

<style>
  .support {
    height: 100%;
    padding: var(--s6) var(--s12);
    display: flex;
    gap: var(--s12);
    align-items: start;
    user-select: text;
    -webkit-user-select: text;
  }

  .support__rows {
    display: grid;
    grid-template-columns: max-content max-content;
    gap: var(--s2) var(--s8);
    font: var(--text-instrument);
  }

  .support__rows dt {
    color: var(--fg-soft);
  }

  .support__corners {
    display: flex;
    gap: var(--s6);
  }

  .support__corners figcaption {
    margin-top: var(--s2);
    font: var(--text-instrument);
    color: var(--fg-soft);
  }

  .support__block {
    --r: 40px;
    width: 180px;
    height: 180px;
    background: var(--solid);
  }

  .support__block--round {
    border-radius: 40px;
  }
</style>
