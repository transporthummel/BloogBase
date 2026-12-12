/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [react(), tailwindcss()],

  // The app loads its scripts from disk, not the network, so Vite's 500 kB
  // web default is too strict. 800 kB leaves the main chunk (737 kB) some room
  // and still warns when it grows noticeably.
  // notice.html: the notice over the game's window (src-tauri/src/notice.rs).
  build: {
    chunkSizeWarningLimit: 800,
    rollupOptions: { input: { main: "index.html", notice: "notice.html" } },
  },

  test: {
    environment: "jsdom",
    setupFiles: ["src/test/setup.ts"],
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`; `.local` holds the
      // WebView2 profiles of second dev instances, written all the time.
      ignored: ["**/src-tauri/**", "**/.local/**"],
    },
  },
}));
