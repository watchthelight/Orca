// <wtl> project: orca | file: apps/desktop/vite.config.ts | author: watchthelight </wtl>
/// <reference types="vitest/config" />
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

// Two pages: the interface, and the small loading window that is on screen while it starts.
export default defineConfig({
  plugins: [svelte()],
  // Keep the Rust compiler's output on screen when the Tauri CLI runs this server.
  clearScreen: false,
  input: {
    main: "index.html",
    splash: "splash.html",
  },
  server: {
    port: 1420,
    // The Tauri window is told to open this exact address, so another port is an error.
    strictPort: true,
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    // WebView2 is Chromium and updates itself, so nothing older needs to be supported.
    target: "chrome120",
  },
  // Tests read stylesheets as text (lib/motion.test.ts), which needs CSS to be processed.
  test: { css: true },
});
