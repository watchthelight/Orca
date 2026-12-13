// <wtl> project: orca | file: apps/desktop/src/lib/doc.ts | author: watchthelight </wtl>
// Reads the small part of Markdown the policies in docs/legal use: headings, paragraphs, lists,
// **strong** and `code`. The result is plain data the page draws as elements, so nothing in a
// document is ever put into the page as markup.

/** A run of text inside a block. */
export interface Run {
  text: string;
  strong: boolean;
  code: boolean;
}

export type Block =
  | { kind: "h1" | "h2" | "p"; runs: Run[] }
  | { kind: "list"; items: Run[][] };

/** Splits a line of text into runs at `**` and backticks. */
export function runs(text: string): Run[] {
  const out: Run[] = [];
  let strong = false;
  let code = false;
  let current = "";
  const push = (): void => {
    if (current !== "") out.push({ text: current, strong, code });
    current = "";
  };
  for (let i = 0; i < text.length; i += 1) {
    if (!code && text.startsWith("**", i)) {
      push();
      strong = !strong;
      i += 1;
    } else if (text[i] === "`") {
      push();
      code = !code;
    } else {
      current += text[i];
    }
  }
  push();
  return out;
}

/** The blocks of a document. HTML comments (the file header) are left out. */
export function parse(source: string): Block[] {
  const lines = source.replace(/<!--[\s\S]*?-->/g, "").split(/\r?\n/);
  const blocks: Block[] = [];
  let paragraph: string[] = [];
  let items: string[] | null = null;
  const flush = (): void => {
    if (paragraph.length > 0) blocks.push({ kind: "p", runs: runs(paragraph.join(" ")) });
    paragraph = [];
    if (items !== null) blocks.push({ kind: "list", items: items.map(runs) });
    items = null;
  };
  for (const line of lines) {
    if (line.trim() === "") {
      flush();
    } else if (line.startsWith("# ")) {
      flush();
      blocks.push({ kind: "h1", runs: runs(line.slice(2).trim()) });
    } else if (line.startsWith("## ")) {
      flush();
      blocks.push({ kind: "h2", runs: runs(line.slice(3).trim()) });
    } else if (line.startsWith("- ")) {
      if (paragraph.length > 0) flush();
      items ??= [];
      items.push(line.slice(2).trim());
    } else if (items !== null && line.startsWith("  ")) {
      items[items.length - 1] += ` ${line.trim()}`;
    } else {
      if (items !== null) flush();
      paragraph.push(line.trim());
    }
  }
  flush();
  return blocks;
}
