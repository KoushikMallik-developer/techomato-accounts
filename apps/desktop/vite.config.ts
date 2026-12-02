import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed port; build targets the WebView2/Chromium runtime.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "chrome105", outDir: "dist" },
  test: { include: ["src/**/*.test.ts"] }, // e2e/ belongs to Playwright
});
