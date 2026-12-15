import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";
import { functionsMixins } from "vite-plugin-functions-mixins";

/** Where `moon run web-backend:dev` serves the API. */
const BACKEND_URL = "http://localhost:3000";

// https://vite.dev/config/
export default defineConfig({
  build: { cssTarget: "esnext" },
  // Same-origin `/api` calls, so the backend's session cookie is sent.
  server: { proxy: { "/api": BACKEND_URL } },
  // Pre-bundling m3-svelte would compile its styles without `functionsMixins`, leaving
  // `--m3-density()` and `--translucent()` unexpanded in dev, so its components lose their sizes.
  optimizeDeps: { exclude: ["m3-svelte"] },
  plugins: [svelte(), functionsMixins({deps: ["../../../../node_modules/m3-svelte"]})],
});
