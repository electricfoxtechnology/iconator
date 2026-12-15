import path from "node:path";
import { expect, test } from "@playwright/test";

const docs = path.resolve(__dirname, "../../docs");
const api =
  process.env.WORKER_URL ?? "https://iconator.electricfoxconsulting-10e.workers.dev";

test.describe.configure({ mode: "serial" });

test.use({
  viewport: { width: 880, height: 980 },
  deviceScaleFactor: 2,
});

test.beforeEach(async ({ page }) => {
  await page.goto(`/web/worker.html?api=${encodeURIComponent(api)}`);
  await expect(page.locator("#health")).toContainText("/healthz 200", {
    timeout: 20_000,
  });
  await expect(page.locator("#meta")).toContainText("icon_id 525", {
    timeout: 20_000,
  });
  await expect(page.locator("#icon-img")).toBeVisible();
  await page.locator("#icon-img").evaluate((el: HTMLImageElement) => el.decode());
});

async function snap(page: import("@playwright/test").Page, name: string) {
  await page.locator("main").screenshot({
    path: path.join(docs, name),
    animations: "disabled",
  });
}

test("screenshot: deployed file lookup src/main.rs", async ({ page }) => {
  await snap(page, "worker-file-rs.png");
});

test("screenshot: deployed package.json filename mapping", async ({ page }) => {
  await page.getByRole("button", { name: "package.json" }).click();
  await expect(page.locator("#meta")).toContainText("icon_id 381");
  await page.locator("#icon-img").evaluate((el: HTMLImageElement) => el.decode());
  await snap(page, "worker-package-json.png");
});

test("screenshot: deployed folder lookup .github", async ({ page }) => {
  await page.getByRole("button", { name: "./.github", exact: true }).click();
  await expect(page.locator("#meta")).toContainText("icon_id 862");
  await page.locator("#icon-img").evaluate((el: HTMLImageElement) => el.decode());
  await snap(page, "worker-folder-github.png");
});

test("screenshot: deployed miss path", async ({ page }) => {
  await page.getByRole("button", { name: "no-such.ext" }).click();
  await expect(page.locator("#meta")).toContainText("HTTP 404");
  await snap(page, "worker-miss.png");
});
