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
    // Polish (Tur12-Q1): split the two heaviest vendor libraries out of the app chunk
    // (index was ~3.7 MB with a >500 kB warning; three/monaco load as their own chunks).
    rollupOptions: {
      output: {
        manualChunks: {
          three: ["three"],
          monaco: ["monaco-editor"],
        },
      },
    },
  },
}));
