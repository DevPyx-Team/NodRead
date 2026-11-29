import { fileURLToPath } from "node:url";

import { defineConfig } from "vite";

// Set by the Tauri CLI when developing on a mobile device or a remote host.
const host = process.env.TAURI_DEV_HOST;

// The interface lives in src/: one HTML page per window (see
// src-tauri/src/ui.rs), next to the TypeScript and styles they load.
const root = fileURLToPath(new URL("./src", import.meta.url));
const pages = ["index", "overlay", "picker", "tray", "test"];

export default defineConfig({
  root,
  clearScreen: false,
  optimizeDeps: { entries: pages.map((page) => `${page}.html`) },
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
  },
  build: {
    target: "es2022",
    outDir: fileURLToPath(new URL("./dist", import.meta.url)),
    emptyOutDir: true,
    rollupOptions: {
      input: Object.fromEntries(pages.map((page) => [page === "index" ? "main" : page, `${root}/${page}.html`])),
    },
  },
});
