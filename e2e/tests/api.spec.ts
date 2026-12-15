import { expect, test } from "@playwright/test";

test("healthz reports ok", async ({ request }) => {
  const response = await request.get("/healthz");
  expect(response.status()).toBe(200);
  await expect(response.json()).resolves.toMatchObject({ status: "ok" });
});

test("file lookup returns rust icon", async ({ request }) => {
  const response = await request.get("/v1/icons/file", {
    params: { path: "src/main.rs" },
  });
  expect(response.status()).toBe(200);
  const body = await response.json();
  expect(body).toMatchObject({
    kind: "file",
    path: "src/main.rs",
    icon_id: 525,
    svg_url: "/v1/icons/525/svg",
  });
});

test("folder lookup returns github icon", async ({ request }) => {
  const response = await request.get("/v1/icons/folder", {
    params: { path: ".github" },
  });
  expect(response.status()).toBe(200);
  const body = await response.json();
  expect(body.icon_id).toBe(862);
  expect(body.kind).toBe("folder");
});

test("unknown file is problem+json 404", async ({ request }) => {
  const response = await request.get("/v1/icons/file", {
    params: { path: "unknown.nope" },
  });
  expect(response.status()).toBe(404);
  expect(response.headers()["content-type"]).toContain("application/problem+json");
  const body = await response.json();
  expect(body.status).toBe(404);
  expect(body.title).toBe("Icon not found");
});

test("svg is served as image/svg+xml", async ({ request }) => {
  const response = await request.get("/v1/icons/525/svg");
  expect(response.status()).toBe(200);
  expect(response.headers()["content-type"]).toContain("image/svg+xml");
  const text = await response.text();
  expect(text).toContain("<svg");
});
