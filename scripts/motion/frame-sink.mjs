// <wtl> project: orca | file: scripts/motion/frame-sink.mjs | author: watchthelight </wtl>
// Takes the frames that scripts/motion/record-*.js sends and writes them to disk. The Playwright
// tool runs those scripts where no file can be written, so they post each frame here.
// Usage: node scripts/motion/frame-sink.mjs <folder> [port]. Listens on 127.0.0.1 only.
import { mkdirSync, writeFileSync, appendFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";

const root = process.argv[2] ?? "target/motion";
const port = Number(process.argv[3] ?? 8791);

createServer((request, response) => {
  const url = new URL(request.url ?? "/", "http://127.0.0.1");
  const chunks = [];
  request.on("data", (chunk) => chunks.push(chunk));
  request.on("end", () => {
    const run = (url.searchParams.get("run") ?? "run").replace(/[^a-z0-9-]/gi, "");
    const folder = join(root, run);
    mkdirSync(folder, { recursive: true });
    const body = Buffer.concat(chunks);
    if (url.pathname === "/frame") {
      const name = (url.searchParams.get("name") ?? "frame.jpg").replace(/[^a-z0-9.-]/gi, "");
      writeFileSync(join(folder, name), body);
    } else if (url.pathname === "/note") {
      appendFileSync(join(folder, "notes.txt"), `${body.toString("utf8")}\n`);
    }
    response.writeHead(204).end();
  });
}).listen(port, "127.0.0.1", () => console.log(`frame sink on 127.0.0.1:${port}, writing to ${root}`));
