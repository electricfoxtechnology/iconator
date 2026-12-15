import path from "node:path";
import { expect, test } from "@playwright/test";

const docs = path.resolve(__dirname, "../../docs");

test.describe.configure({ mode: "serial" });

test.use({
  viewport: { width: 880, height: 900 },
  deviceScaleFactor: 2,
});

test.beforeEach(async ({ page }) => {
  await page.goto("/web/index.html");
  await expect(page.locator("#meta")).toContainText("icon_id 525", {
    timeout: 15_000,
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

test("screenshot: file lookup src/main.rs", async ({ page }) => {
  await snap(page, "demo-file-rs.png");
});

test("screenshot: package.json filename mapping", async ({ page }) => {
  await page.getByRole("button", { name: "package.json" }).click();
  await expect(page.locator("#meta")).toContainText("icon_id 381");
  await page.locator("#icon-img").evaluate((el: HTMLImageElement) => el.decode());
  await snap(page, "demo-package-json.png");
});

test("screenshot: folder lookup .github", async ({ page }) => {
  await page.getByRole("button", { name: "./.github", exact: true }).click();
  await expect(page.locator("#meta")).toContainText("icon_id 862");
  await page.locator("#icon-img").evaluate((el: HTMLImageElement) => el.decode());
  await snap(page, "demo-folder-github.png");
});

test("screenshot: miss path", async ({ page }) => {
  await page.getByRole("button", { name: "no-such.ext" }).click();
  await expect(page.locator("#meta")).toContainText("no icon");
  await snap(page, "demo-miss.png");
});
