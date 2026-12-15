import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  testIgnore: ["worker.spec.ts", "worker-screenshots.spec.ts"],
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  use: {
    baseURL: process.env.BASE_URL ?? "http://127.0.0.1:8765",
    trace: "on-first-retry",
    ...devices["Desktop Chrome"],
    // Local: system Chrome (avoids downloading Playwright's Chromium).
    // CI: Playwright Chromium installed by `npx playwright install --with-deps chromium`.
    ...(process.env.CI ? {} : { channel: "chrome" }),
  },
  webServer: process.env.BASE_URL
    ? undefined
    : {
        command: "node static-server.mjs",
        url: "http://127.0.0.1:8765/web/index.html",
        reuseExistingServer: !process.env.CI,
      },
});
