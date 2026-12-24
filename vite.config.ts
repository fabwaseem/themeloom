// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": `${import.meta.dirname}/src` } },
  clearScreen: false,
  // Found up front, so the first visit to a view does not reload the window.
  optimizeDeps: { entries: ["index.html", "src/**/*.{ts,tsx}"] },
  server: { port: 1441, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/.fixtures/**"] } },
  build: { target: ["chrome120", "safari17"], chunkSizeWarningLimit: 1400, assetsInlineLimit: 0 },
  test: { include: ["src/**/*.test.ts"] },
});
