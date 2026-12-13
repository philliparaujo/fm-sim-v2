import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  // Relative base so the build works under any path (e.g. GitHub Pages' /fm-sim-v2/).
  base: "./",
  plugins: [svelte()],
  build: {
    target: "es2022",
    // Three.js alone is ~550 kB minified (~150 kB gzipped); that's expected.
    chunkSizeWarningLimit: 800,
  },
});
