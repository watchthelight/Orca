// <wtl> project: orca | file: apps/desktop/build-lab.mjs | author: watchthelight </wtl>
// Builds the pages with the design laboratory in them, into dist-lab/, for a debug program a
// test machine runs without the development server:
//
//   pnpm tauri build --debug --no-bundle --config src-tauri/tauri.lab.conf.json
//
// The laboratory is kept by building as development (main.ts asks import.meta.env.DEV). A
// release never uses this: it builds dist/ with `pnpm build`.
process.env.NODE_ENV = "development";
const { build } = await import("vite");
await build({ mode: "development", build: { outDir: "dist-lab", emptyOutDir: true } });
