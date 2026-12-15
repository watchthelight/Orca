// <wtl> project: orca | file: apps/desktop/src/lib/preview.ts | author: watchthelight </wtl>
// PREVIEW ONLY, for the Settings A/B pairs of 2026-12-14 (docs/design/settings-ab.md). The
// design laboratory's address picks a variant per pair: `ab=1a,2b,3a,4b`. A pair left out, and
// every address of the real program, shows the current Settings. Removed with every branch it
// feeds once the owner has chosen.

/** The four pairs: 1 Friends order, 2 Wording, 3 Proportions and grouping, 4 Motion. */
export type Pair = 1 | 2 | 3 | 4;
export type Variant = "current" | "a" | "b";

function read(): Map<number, Variant> {
  const chosen = new Map<number, Variant>();
  if (typeof location === "undefined") return chosen;
  const wish = new URLSearchParams(location.search).get("ab") ?? "";
  for (const part of wish.split(",")) {
    const match = /^([1-4])([ab])$/.exec(part.trim());
    if (match !== null) chosen.set(Number(match[1]), match[2] as Variant);
  }
  return chosen;
}

const chosen = read();

/** The variant shown for a pair. */
export function ab(pair: Pair): Variant {
  return chosen.get(pair) ?? "current";
}
