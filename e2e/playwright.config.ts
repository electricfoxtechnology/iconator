import { defineConfig } from "@playwright/test";

const baseURL = process.env.BASE_URL ?? "http://127.0.0.1:3000";
const startLocalServer = !process.env.BASE_URL;

export default defineConfig({
  testDir: "./tests",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  use: {
    baseURL,
    trace: "on-first-retry",
  },
  webServer: startLocalServer
    ? {
        command: `${process.env.HOME}/.cargo/bin/cargo run`,
        cwd: "..",
        url: "http://127.0.0.1:3000/healthz",
        reuseExistingServer: true,
        timeout: 120_000,
      }
    : undefined,
});
