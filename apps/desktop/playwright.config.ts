// End-to-end tests drive the REAL desktop app (Tauri + WebView2 + Rust backend) over the
// WebView2 remote-debugging port. The UI is served by Vite, as in `tauri dev`.
// Run: npm run e2e   (SLOW=800 npm run e2e to watch more slowly)
import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./e2e",
  timeout: 90_000,
  workers: 1, // one app window at a time
  fullyParallel: false,
  reporter: [["list"], ["html", { open: "never" }]],
  webServer: { command: "npm run dev", port: 1420, reuseExistingServer: true, timeout: 60_000 },
});
