import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  testMatch: "worker-screenshots.spec.ts",
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  use: {
    baseURL: "http://127.0.0.1:8765",
    trace: "on-first-retry",
    ...devices["Desktop Chrome"],
    ...(process.env.CI ? {} : { channel: "chrome" }),
  },
  webServer: {
    command: "node static-server.mjs",
    url: "http://127.0.0.1:8765/web/worker.html",
    reuseExistingServer: !process.env.CI,
  },
});
