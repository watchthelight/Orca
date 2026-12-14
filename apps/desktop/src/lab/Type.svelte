<!-- <wtl> project: orca | file: apps/desktop/src/lab/Type.svelte | author: watchthelight </wtl> -->
<!-- Orca's type, as the window this page runs in draws it. The top says, for each of the three
     faces, whether the engine is drawing the shipped file or has fallen back to another face:
     it measures one line in the face and the same line in the fallbacks alone, and a face that
     measures like its fallback is not there. Below, one line in every --text token of
     styles/tokens.css with what the engine computed for it. Nothing here is typed in by hand:
     a capture of this page is the record of what a build really draws. -->
<script lang="ts">
  import { onMount } from "svelte";

  type Face = { name: string; role: string; family: string; fallback: string; spec: string };
  type Read = Face & { state: string; ok: boolean };

  const sans: Face = { name: "DM Sans", role: "interface and text", family: '"DM Sans Variable"', fallback: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif', spec: "400 14px" };
  const serif: Face = { name: "Cormorant Garamond", role: "large titles, 28 px and up", family: '"Cormorant Garamond Variable"', fallback: 'Georgia, "Times New Roman", serif', spec: "600 34px" };
  const mono: Face = { name: "DM Mono", role: "codes and measured numbers", family: '"DM Mono"', fallback: '"Cascadia Mono", Consolas, ui-monospace, monospace', spec: "400 12px" };
  const faces: Face[] = [sans, serif, mono];

  const tokens = [
    ["--text-meta", "Added by Kai, 3:42"],
    ["--text-body", "The people in your Pod see this name."],
    ["--text-strong", "A distant horizon"],
    ["--text-action", "Create a Pod"],
    ["--text-label", "Spotify"],
    ["--text-heading", "Queue"],
    ["--text-subtitle", "Northern Lights"],
    ["--text-title", "A distant horizon, 1979"],
    ["--text-display", "Follow the sun"],
    ["--text-code", "K7VX4P"],
    ["--text-code-small", "4827"],
    ["--text-instrument", "P2P, RTT 38ms, Drift -15ms"],
  ] as const;

  const sample = "Hamburgefonstiv 0123456789 RAGagy";

  let read = $state<Read[]>([]);
  let optical = $state("");
  let numerals = $state("");
  let computed = $state<Record<string, string>>({});
  let rows = $state<HTMLElement | undefined>();

  function width(font: string, text: string, more = ""): number {
    const probe = document.createElement("span");
    probe.style.cssText = `position:absolute;visibility:hidden;white-space:nowrap;font:${font};${more}`;
    probe.textContent = text;
    document.body.append(probe);
    const wide = probe.getBoundingClientRect().width;
    probe.remove();
    return Math.round(wide * 100) / 100;
  }

  onMount(async () => {
    await Promise.all(faces.map((face) => document.fonts.load(`${face.spec} ${face.family}`, sample)));
    await document.fonts.ready;
    read = faces.map((face) => {
      const own = width(`${face.spec} ${face.family}, ${face.fallback}`, sample);
      const other = width(`${face.spec} ${face.fallback}`, sample);
      const known = document.fonts.check(`${face.spec} ${face.family}`, sample);
      const ok = known && own !== other;
      return { ...face, ok, state: ok ? `drawn from the shipped file (${own} px wide; the fallback alone is ${other} px)` : `NOT DRAWN: fallback (${own} px, the fallback alone ${other} px, engine says ${known ? "loaded" : "not loaded"})` };
    });
    const small = `400 12px ${sans.family}`;
    const auto = width(small, sample, "font-optical-sizing:auto");
    const none = width(small, sample, "font-optical-sizing:none");
    optical = auto === none ? `NOT ACTIVE (12 px text is ${auto} px wide either way)` : `active (12 px text is ${auto} px wide with it, ${none} px without)`;
    // A hanging 3, 4, 7 or 9 goes below the line; a lining one stands on it. The canvas draws
    // with the same face, so how far the ink goes down says which the engine uses.
    const ink = document.createElement("canvas").getContext("2d");
    if (ink !== null) {
      ink.font = `600 100px ${serif.family}`;
      const below = Math.round(ink.measureText("3479").actualBoundingBoxDescent);
      numerals = below > 8 ? `HANGING (ink ${below} px under the line at 100 px)` : `lining (ink ${below} px under the line at 100 px)`;
    }
    const next: Record<string, string> = {};
    for (const line of rows?.querySelectorAll<HTMLElement>("[data-token]") ?? []) {
      const style = getComputedStyle(line);
      const face = (style.fontFamily.split(",")[0] ?? "").replaceAll('"', "");
      next[line.dataset.token ?? ""] = `${face}, ${style.fontWeight}, ${Math.round(parseFloat(style.fontSize) * 10) / 10}/${Math.round(parseFloat(style.lineHeight) * 10) / 10} px`;
    }
    computed = next;
  });
</script>

<div class="type">
  <h1 class="type__head">Type</h1>
  <dl class="type__faces">
    {#each read as face (face.name)}
      <dt>{face.name}</dt>
      <dd>{face.role}</dd>
      <dd class:type__bad={!face.ok}>{face.state}</dd>
    {/each}
    <dt>Optical size</dt>
    <dd>DM Sans, set by the engine from the font size</dd>
    <dd class:type__bad={optical.startsWith("NOT")}>{optical}</dd>
    <dt>Numerals</dt>
    <dd>Cormorant Garamond, in a title</dd>
    <dd class:type__bad={numerals.startsWith("HANGING")}>{numerals}</dd>
  </dl>
  <div class="type__rows" bind:this={rows}>
    {#each tokens as [token, text] (token)}
      <div class="type__row">
        <span class="type__name">{token}<br />{computed[token] ?? ""}</span>
        <span data-token={token} style={`font: var(${token})`}>{text}</span>
      </div>
    {/each}
  </div>
</div>

<style>
  .type {
    height: 100%;
    overflow: auto;
    padding: var(--s5) var(--s8);
    display: grid;
    align-content: start;
    gap: var(--s4);
    /* The fluid title measures against this column, as it does against the stage. */
    container-type: inline-size;
  }

  .type__head {
    font: var(--text-heading);
  }

  .type__faces {
    display: grid;
    grid-template-columns: max-content max-content 1fr;
    gap: var(--s1) var(--s5);
    margin: 0;
    font: var(--text-meta);
  }

  .type__faces dt {
    font-weight: 600;
  }

  .type__faces dd {
    margin: 0;
    color: var(--fg-soft);
  }

  .type__faces .type__bad {
    color: var(--close);
    font-weight: 600;
  }

  .type__rows {
    display: grid;
    gap: var(--s2);
  }

  .type__row {
    display: grid;
    grid-template-columns: 220px 1fr;
    align-items: baseline;
    gap: var(--s5);
    border-top: 1px solid var(--rule-soft);
    padding-top: var(--s2);
  }

  .type__name {
    font: var(--text-instrument);
    color: var(--fg-soft);
  }
</style>
