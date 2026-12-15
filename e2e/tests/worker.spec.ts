import { expect, test } from "@playwright/test";

test("healthz", async ({ request }) => {
  const res = await request.get("/healthz");
  expect(res.status()).toBe(200);
  expect(await res.json()).toEqual({ status: "ok" });
});

test("readyz", async ({ request }) => {
  const res = await request.get("/readyz");
  expect(res.status()).toBe(200);
  expect(await res.json()).toEqual({ status: "ready" });
});

test("file lookup src/main.rs is 525", async ({ request }) => {
  const res = await request.get("/v1/icons/file", { params: { path: "src/main.rs" } });
  expect(res.status()).toBe(200);
  expect(res.headers()["content-type"]).toMatch(/application\/json/);
  expect(await res.json()).toEqual({
    icon_id: 525,
    kind: "file",
    path: "src/main.rs",
    svg_url: "/v1/icons/525/svg",
  });
});

test("filename mapping package.json is 381", async ({ request }) => {
  const res = await request.get("/v1/icons/file", { params: { path: "package.json" } });
  expect(res.status()).toBe(200);
  expect((await res.json()).icon_id).toBe(381);
});

test("folder lookup .github is 862", async ({ request }) => {
  const res = await request.get("/v1/icons/folder", { params: { path: ".github" } });
  expect(res.status()).toBe(200);
  expect(await res.json()).toEqual({
    icon_id: 862,
    kind: "folder",
    path: ".github",
    svg_url: "/v1/icons/862/svg",
  });
});

test("empty path is problem+json 400", async ({ request }) => {
  const res = await request.get("/v1/icons/file?path=");
  expect(res.status()).toBe(400);
  expect(res.headers()["content-type"]).toMatch(/application\/problem\+json/);
  const body = await res.json();
  expect(body.type).toBe("https://iconator.local/problems/invalid-path");
  expect(body.detail).toBe("path must not be empty");
});

test("unknown extension is problem+json 404", async ({ request }) => {
  const res = await request.get("/v1/icons/file", { params: { path: "unknown.nope" } });
  expect(res.status()).toBe(404);
  expect(res.headers()["content-type"]).toMatch(/application\/problem\+json/);
  expect((await res.json()).type).toBe("https://iconator.local/problems/not-found");
});

test("traversal is rejected", async ({ request }) => {
  const res = await request.get("/v1/icons/file", { params: { path: "foo/../bar.rs" } });
  expect(res.status()).toBe(400);
  expect((await res.json()).type).toBe("https://iconator.local/problems/invalid-path");
});

test("svg 525 is image/svg+xml from R2", async ({ request }) => {
  const res = await request.get("/v1/icons/525/svg");
  expect(res.status()).toBe(200);
  expect(res.headers()["content-type"]).toMatch(/image\/svg\+xml/);
  expect(res.headers()["cache-control"]).toMatch(/max-age=31536000/);
  const body = await res.text();
  expect(body).toContain("<svg");
  expect(body.length).toBeGreaterThan(32);
});

test("icon metadata 525", async ({ request }) => {
  const res = await request.get("/v1/icons/525");
  expect(res.status()).toBe(200);
  expect(await res.json()).toEqual({
    icon_id: 525,
    svg_url: "/v1/icons/525/svg",
  });
});

test("missing svg is 404", async ({ request }) => {
  const res = await request.get("/v1/icons/999999/svg");
  expect(res.status()).toBe(404);
  expect((await res.json()).type).toBe("https://iconator.local/problems/icon-missing");
});

test("batch mixed results", async ({ request }) => {
  const res = await request.post("/v1/icons/lookup", {
    data: {
      entries: [
        { path: "src/main.rs", kind: "file" },
        { path: "unknown.nope", kind: "file" },
        { path: "src", kind: "folder" },
      ],
    },
  });
  expect(res.status()).toBe(200);
  expect(await res.json()).toEqual({
    results: [
      {
        icon_id: 525,
        kind: "file",
        path: "src/main.rs",
        svg_url: "/v1/icons/525/svg",
      },
      {
        icon_id: null,
        kind: "file",
        path: "unknown.nope",
        svg_url: null,
      },
      {
        icon_id: 1054,
        kind: "folder",
        path: "src",
        svg_url: "/v1/icons/1054/svg",
      },
    ],
  });
});

test("openapi is served", async ({ request }) => {
  const res = await request.get("/api-doc/openapi.json");
  expect(res.status()).toBe(200);
  const body = await res.json();
  expect(body.openapi).toBe("3.1.0");
  expect(body.paths["/v1/icons/file"]).toBeTruthy();
});
