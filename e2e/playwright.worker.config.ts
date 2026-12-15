import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  testMatch: "worker.spec.ts",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  use: {
    baseURL: process.env.WORKER_URL ?? "http://127.0.0.1:8787",
    trace: "on-first-retry",
    ...devices["Desktop Chrome"],
    ...(process.env.CI ? {} : { channel: "chrome" }),
  },
  webServer: process.env.WORKER_URL
    ? undefined
    : {
        command:
          "npm run seed-local --prefix .. && npx --prefix .. wrangler dev --port 8787",
        url: "http://127.0.0.1:8787/healthz",
        reuseExistingServer: !process.env.CI,
        timeout: 180_000,
      },
});
