import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri v2 expectations: fixed port 1420, no clearing the screen, env prefix.
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
    watch: { ignored: ["**/src-tauri/**"] },
    // `npm run dev:mock` reads an example project from the repository (read-only).
    fs: mode === "mock" ? { allow: [".."] } : undefined,
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari14",
    minify: !process.env.TAURI_ENV_DEBUG ? ("esbuild" as const) : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
    // Split the heaviest vendor library (monaco) out of the main app chunk.
    rollupOptions: {
      output: {
        manualChunks: {
          monaco: ["monaco-editor"],
        },
      },
    },
  },
}));
