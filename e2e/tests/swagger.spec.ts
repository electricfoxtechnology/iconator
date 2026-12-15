import { expect, test } from "@playwright/test";

test("swagger ui html is served", async ({ request }) => {
  const response = await request.get("/docs/");
  expect(response.status()).toBe(200);
  const html = await response.text();
  expect(html.toLowerCase()).toContain("swagger");
});

test("openapi document is json", async ({ request }) => {
  const response = await request.get("/api-doc/openapi.json");
  expect(response.status()).toBe(200);
  const body = await response.json();
  expect(body.openapi).toMatch(/^3\./);
  expect(body.paths["/v1/icons/file"]).toBeTruthy();
});
