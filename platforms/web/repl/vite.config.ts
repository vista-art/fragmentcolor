import { defineConfig } from "vite";
import wasm from "vite-plugin-wasm";

// WebAssembly ESM integration. The default build target runs top-level await natively,
// and workers build as ES modules so a worker that imports WebAssembly can use it too.
export default defineConfig({
  plugins: [wasm()],
  server: {
    headers: {
      'Cross-Origin-Opener-Policy': 'same-origin',
      'Cross-Origin-Embedder-Policy': 'require-corp',
    },
  },
  worker: {
    format: "es",
    plugins: () => [wasm()],
  },
});

