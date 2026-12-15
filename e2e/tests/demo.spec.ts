import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/web/index.html");
  await expect(page.locator("#meta")).toContainText(/icon_id 525|Ready/, {
    timeout: 15_000,
  });
});

test("loads WASM and looks up src/main.rs", async ({ page }) => {
  await expect(page.locator("#meta")).toContainText("icon_id 525");
  await expect(page.locator("#icon-img")).toBeVisible();
  await expect(page.locator("#icon-img")).toHaveAttribute("src", /\/525\.svg$/);
  const naturalWidth = await page.locator("#icon-img").evaluate((el: HTMLImageElement) => {
    if (!el.complete) {
      return new Promise<number>((resolve, reject) => {
        el.addEventListener("load", () => resolve(el.naturalWidth));
        el.addEventListener("error", () => reject(new Error("svg failed to load")));
      });
    }
    return el.naturalWidth;
  });
  expect(naturalWidth).toBeGreaterThan(0);
});

test("filename mapping beats generic json", async ({ page }) => {
  await page.getByRole("button", { name: "package.json" }).click();
  await expect(page.locator("#meta")).toContainText("icon_id 381");
});

test("folder preset .github", async ({ page }) => {
  await page.getByRole("button", { name: "./.github", exact: true }).click();
  await expect(page.locator("#meta")).toContainText("icon_id 862");
});

test("miss path shows empty state", async ({ page }) => {
  await page.getByRole("button", { name: "no-such.ext" }).click();
  await expect(page.locator("#meta")).toContainText("no icon");
  await expect(page.locator("#icon-img")).toBeHidden();
});

test("traversal does not throw", async ({ page }) => {
  await page.locator("#path").fill("foo/../bar.rs");
  await page.getByRole("button", { name: "Lookup file" }).click();
  await expect(page.locator("#meta")).toContainText("no icon");
});

test("iconBase builds R2-style URLs", async ({ page }) => {
  await page.locator("#icon-base").fill("https://icons.example.com/");
  await page.locator("#path").fill("src/main.rs");
  await page.getByRole("button", { name: "Lookup file" }).click();
  await expect(page.locator("#meta")).toContainText("icon_id 525");
  await expect(page.locator("#icon-img")).toHaveAttribute(
    "src",
    "https://icons.example.com/525.svg",
  );
});

test("query param iconBase is applied", async ({ page }) => {
  await page.goto("/web/index.html?iconBase=https://cdn.example/icons");
  await expect(page.locator("#icon-base")).toHaveValue("https://cdn.example/icons");
  await expect(page.locator("#meta")).toContainText("https://cdn.example/icons/525.svg");
});
