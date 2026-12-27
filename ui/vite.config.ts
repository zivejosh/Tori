import { svelte } from "@sveltejs/vite-plugin-svelte";
import { visualizer } from "rollup-plugin-visualizer";
import { defineConfig } from "vite";

const debug = !!process.env.TAURI_ENV_DEBUG;

export default defineConfig({
  // `ANALYZE=1 npm run build` draws what takes the space in dist/stats.html.
  plugins: [svelte(), !!process.env.ANALYZE && visualizer({ filename: "dist/stats.html" })],
  clearScreen: false,
  server: { strictPort: true },
  build: {
    // Fonts stay files: the content policy does not allow inlined ones.
    assetsInlineLimit: 0,
    // The oldest web engines Tauri runs on. The styles need newer ones than
    // Tauri's own suggestion of chrome105 and safari13.
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome111" : "safari16",
    modulePreload: { polyfill: false },
    minify: !debug,
    sourcemap: debug,
  },
});
