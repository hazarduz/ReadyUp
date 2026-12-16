import { defineConfig } from "vite";

// Tauri-specific tweaks per https://tauri.app/start/frontend/vite/
export default defineConfig(async () => ({
  // Tauri expects a fixed port, fail if that port is not available.
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      // Don't watch the Rust side; the Tauri CLI handles rebuilding it.
      ignored: ["**/src-tauri/**"],
    },
  },
  // Don't minify for debug builds; keep sourcemaps for Tauri's inspector.
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari13",
    minify: !process.env.TAURI_ENV_DEBUG ? "esbuild" : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
  clearScreen: false,
}));
