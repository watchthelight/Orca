// <wtl> project: orca | file: apps/desktop/src/lib/doc.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import privacy from "../../../../docs/legal/privacy.md?raw";
import terms from "../../../../docs/legal/terms.md?raw";
import { parse, runs } from "./doc";

describe("the policy reader", () => {
  it("splits strong and code runs", () => {
    expect(runs("a **b** `c`")).toEqual([
      { text: "a ", strong: false, code: false },
      { text: "b", strong: true, code: false },
      { text: " ", strong: false, code: false },
      { text: "c", strong: false, code: true },
    ]);
  });

  it("reads headings, paragraphs and lists with wrapped items", () => {
    const blocks = parse("<!-- head -->\n# Title\n\nOne\ntwo.\n\n- first\n  more\n- second\n\n## Next\n");
    expect(blocks.map((block) => block.kind)).toEqual(["h1", "p", "list", "h2"]);
    expect(blocks[1]).toEqual({ kind: "p", runs: [{ text: "One two.", strong: false, code: false }] });
    expect(blocks[2]).toEqual({
      kind: "list",
      items: [
        [{ text: "first more", strong: false, code: false }],
        [{ text: "second", strong: false, code: false }],
      ],
    });
  });

  it("reads both policies, starting with their titles", () => {
    expect(parse(privacy)[0]).toEqual({
      kind: "h1",
      runs: [{ text: "Privacy policy", strong: false, code: false }],
    });
    expect(parse(terms)[0]?.kind).toBe("h1");
    expect(privacy).toContain("orca@watchthelight.org");
  });
});
