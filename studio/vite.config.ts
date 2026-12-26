import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri v2 expectations: fixed port 1420, no clearing the screen, env prefix.
export default defineConfig(() => ({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari14",
    minify: !process.env.TAURI_ENV_DEBUG ? ("oxc" as const) : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
    // Polish (Tur12-Q1): split the two heaviest vendor libraries out of the app chunk
    // (index was ~3.7 MB with a >500 kB warning; three/monaco load as their own chunks).
    rollupOptions: {
      output: {
        manualChunks: (id) => {
          if (/node_modules[\\/]three[\\/]/.test(id)) return "three";
          if (/node_modules[\\/]monaco-editor[\\/]/.test(id)) return "monaco";
          return undefined;
        },
      },
    },
  },
}));
