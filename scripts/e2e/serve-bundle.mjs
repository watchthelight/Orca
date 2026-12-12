// <wtl> project: orca | file: scripts/e2e/serve-bundle.mjs | author: watchthelight </wtl>
// Serves the built interface on port 1420 with the release program's content security policy as
// a response header, so that the debug build, which loads its pages from that port, runs them
// under the policy the release program applies. Every violation the browser reports is written
// to a file, one JSON line each.
//
//   pnpm -C apps/desktop build
//   node scripts/e2e/serve-bundle.mjs [report file]        (default target/e2e/csp-reports.jsonl)
//   node scripts/e2e/two-instances.mjs --policy-reports target/e2e/csp-reports.jsonl
//
// With --policy-reports the Pod script reads that file itself: its run fails when the policy
// blocked anything during the Pod.
//
// The development server must not be running: it uses the same port. This server listens on the
// loopback addresses only and serves nothing outside apps/desktop/dist.

import { createServer } from "node:http";
import { appendFile, mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const dist = path.join(root, "apps", "desktop", "dist");
const reports = path.resolve(process.argv[2] ?? path.join(root, "target", "e2e", "csp-reports.jsonl"));

const config = JSON.parse(
  await readFile(path.join(root, "apps", "desktop", "src-tauri", "tauri.conf.json"), "utf8"),
);
const policy = Object.entries(config.app.security.csp)
  .map(([directive, sources]) => `${directive} ${sources}`)
  .concat(["report-uri /__csp"])
  .join("; ");

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".woff2": "font/woff2",
};

await mkdir(path.dirname(reports), { recursive: true });
await writeFile(reports, "");

async function answer(request, response) {
  if (request.url === "/__csp") {
    let body = "";
    for await (const chunk of request) {
      body += chunk;
      if (body.length > 64 * 1024) break;
    }
    await appendFile(reports, `${body.replaceAll("\n", " ")}\n`);
    response.writeHead(204).end();
    return;
  }
  let asked;
  try {
    asked = decodeURIComponent(new URL(request.url ?? "/", "http://localhost").pathname);
  } catch {
    response.writeHead(400).end();
    return;
  }
  const file = path.join(dist, asked === "/" ? "index.html" : asked);
  if (file !== dist && !file.startsWith(dist + path.sep)) {
    response.writeHead(403).end();
    return;
  }
  try {
    const bytes = await readFile(file);
    response.writeHead(200, {
      "Content-Type": types[path.extname(file)] ?? "application/octet-stream",
      "Content-Security-Policy": policy,
      "Cache-Control": "no-store",
    });
    response.end(bytes);
  } catch {
    response.writeHead(404).end();
  }
}

for (const host of ["127.0.0.1", "::1"]) {
  createServer(answer).listen(1420, host);
}
console.log(`serving ${dist} on port 1420`);
console.log(`policy: ${policy}`);
console.log(`reports go to ${reports}`);
