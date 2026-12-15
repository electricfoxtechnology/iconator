# Iconator

Compile-time FST file and folder icon lookup, delivered three ways from one hardened library. Given a path you get a numeric icon ID; SVGs stay outside the lookup artefact.

| Shape | Branch | Use when |
|---|---|---|
| **Cloudflare Worker** | `worker` (this branch) | Public HTTP API, lowest ops, global single-digit-ms latency |
| **WASM in the browser** | `wasm` (merged here) | Extensions, offline, or zero-infrastructure clients |
| **Axum** | `web-server` | Environments outside Cloudflare; original assignment delivery |

Structured for maintainability like `electric-api`: thin modules, a reusable lookup core, and a thin delivery layer. Lookups are pure functions over three compile-time `fst::Map` tables. There is no database, no authentication, and no user state.

The original assignment required a web server plus a short design note. That HTTP implementation lives on **`web-server`**. This document is the matching design record for the recommended production HTTP shape (a Cloudflare Worker) and the zero-server sibling (WASM), with the choices made, the alternatives rejected, and why.

```bash
curl "https://iconator.electricfoxconsulting-10e.workers.dev/v1/icons/file?path=src/main.rs"
# {"icon_id":525,"kind":"file","path":"src/main.rs","svg_url":"/v1/icons/525/svg"}
```

```js
import { init, lookupFile, lookupFolder, iconUrl } from "./iconator.js";

await init(); // iconBase defaults to ../icons
lookupFile("src/main.rs");     // 525
lookupFile("package.json");    // 381 (filename map beats generic json)
lookupFolder("./.github");     // 862
iconUrl(525);                  // ../icons/525.svg
```

## Cloudflare Worker (recommended production HTTP)

A `workers-rs` fetch handler on the edge. It calls the same `lookup_file_str` / `lookup_folder_str` as WASM and Axum. SVGs come from R2 bucket `iconator-icons` (binding `ICONS`), keys `{id}.svg`.

Playwright screenshots of the **deployed** Worker at [iconator.electricfoxconsulting-10e.workers.dev](https://iconator.electricfoxconsulting-10e.workers.dev) (`web/worker.html` fetching live JSON and R2 SVGs).

![File lookup on the deployed Worker: src/main.rs → icon 525](docs/worker-file-rs.png)

![Filename mapping on the deployed Worker: package.json → icon 381](docs/worker-package-json.png)

![Folder lookup on the deployed Worker: .github → icon 862](docs/worker-folder-github.png)

![Miss on the deployed Worker: unknown extension → problem+json 404](docs/worker-miss.png)

Regenerate with `cd e2e && WORKER_URL=https://iconator.electricfoxconsulting-10e.workers.dev npx playwright test --config playwright.worker-screenshots.config.ts`.

```mermaid
C4Context
  title Iconator Worker — context and container

  Person(dev, "HTTP client", "Looks up file and folder icons")
  System(worker, "Iconator Worker", "Rust on Cloudflare Workers")
  System_Ext(r2, "R2 iconator-icons", "{id}.svg")
  System_Ext(wasm, "WASM library", "Zero-server sibling")
  System_Ext(axum, "Axum (web-server)", "Portable HTTP fallback")

  Rel(dev, worker, "GET /v1/icons/...")
  Rel(worker, r2, "R2 binding ICONS")
  Rel(dev, wasm, "Optional in-browser")
  Rel(dev, axum, "Optional non-Cloudflare")
```

Live: https://iconator.electricfoxconsulting-10e.workers.dev — edge startup **4 ms**.

## WASM demo

Playwright screenshots of `web/index.html` (WASM loaded in Chromium, SVGs from local `icons/`).

![File lookup: src/main.rs → icon 525](docs/demo-file-rs.png)

![Filename mapping: package.json → icon 381](docs/demo-package-json.png)

![Folder lookup: .github → icon 862](docs/demo-folder-github.png)

![Miss: unknown extension → no icon](docs/demo-miss.png)

Regenerate with `cd e2e && npx playwright test tests/screenshots.spec.ts`.

## Architecture

```mermaid
C4Context
  title Iconator — context and container

  Person(client, "HTTP / page / extension", "Looks up file and folder icons")
  System(lib, "Iconator library", "Pure FST lookup")
  System(worker, "Cloudflare Worker", "Recommended HTTP")
  System_Ext(r2, "R2 iconator-icons", "{id}.svg")
  System(wasm, "WASM + JS", "Zero-server sibling")
  System_Ext(axum, "Axum (web-server)", "Portable HTTP fallback")

  Rel(client, worker, "GET /v1/icons/...")
  Rel(worker, lib, "lookup_file_str / lookup_folder_str")
  Rel(worker, r2, "binding ICONS")
  Rel(client, wasm, "lookupFile / lookupFolder")
  Rel(wasm, lib, "same maps")
  Rel(client, axum, "Optional non-Cloudflare")
```

Single crate with `rlib` (native tests and reuse) plus `cdylib` (`wasm-pack` **or** `worker-build`). Features `wasm` and `worker` are mutually exclusive. The pure lookup is not duplicated.

Handlers stay thin. Lookup lives in `maps` / `path` / `lookup`. HTTP JSON lives in `api.rs`. The Worker adapter only translates fetch + R2. That matches the `electric-api` split so the code stays easy to test and to extend without growing a single large file.

```
src/
  lib.rs          # module tree + re-exports
  maps.rs         # compile-time FST maps (filename, extension, folder)
  path.rs         # string normalisation; no filesystem
  lookup.rs       # get_icon_for_file / get_icon_for_folder (no panics)
  api.rs          # HTTP dispatch, JSON, problem+json (always on)
  wasm.rs         # wasm-bindgen exports (feature = "wasm")
  worker.rs       # workers-rs fetch + R2 (feature = "worker")
web/              # WASM demo + Worker live-API page
openapi/          # static OpenAPI (Axum-compatible)
wrangler.jsonc    # Worker + R2 binding ICONS
deploy/r2/        # remote sync + local seed
e2e/              # Playwright (demo, Worker contract, screenshots)
icons/{id}.svg    # host-supplied assets
```

The lookup never touches a filesystem. `path.rs` accepts a string, normalises separators, rejects junk and traversal, then looks up the last component in the filename / extension / folder maps.

## Tech choices

### HTTP delivery: Cloudflare Worker (`workers-rs`)

**Chosen:** Cloudflare Workers + `workers-rs` 0.9 + `worker-build`, behind a `worker` Cargo feature. Shared `src/api.rs` dispatch so native tests cover the Axum JSON contract without the Workers runtime.

**Not chosen:**
- **Axum on a VM/container** — delivered on `web-server`. Right for the assignment and for environments outside Cloudflare.
- **Axum *inside* the Worker** (`worker` crate `http` feature) — extra HTTP stack for a handful of routes.
- **TypeScript Worker** — would re-implement lookup or FFI to WASM; the maps are already Rust.
- **Actix-web / tiny_http** — same reasons as `web-server`: ecosystem and operational surface. They also do not run on the Workers runtime.

**Why:** The mapping is compile-time static. A Rust Worker keeps the logic in the same language, delivers global low latency, and removes conventional server operations while preserving the Axum JSON contract. Framework throughput is not the constraint.

### Browser delivery: WASM

**Chosen:** `wasm32-unknown-unknown` + `wasm-bindgen` + `wasm-pack --target web`, behind a `wasm` Cargo feature.

**Not chosen:**
- Serving HTTP from the browser.
- **`no_std`** — extra work. `wasm32-unknown-unknown` already has `std`; `fst` uses `std`; filesystem APIs are unused.
- Always-on `wasm-bindgen` — native `cargo test` stays an ordinary rlib.

**Why:** Ideal for IDE-style sidebars, offline use, and privacy-sensitive environments. Lookups are pure functions with no I/O after the maps load. Keep `std`. Add a small path shim. Export `lookupFile` / `lookupFolder`.

### Database: none

**Chosen:** Pure in-memory. The three `fst::Map` tables are built at compile time (`build.rs`) and embedded.

**Not chosen:** SQLite, sled, Postgres, Redis, IndexedDB, D1, KV, or any other store.

**Why:** The mapping is completely static. There is no mutable state, no user data, and no requirement to record queries or update icons at runtime. A database would add complexity and failure modes for zero benefit. Analytics, if needed later, belong in Workers logs or Analytics Engine.

### Icon assets: R2 binding (HTTP) / host URL (WASM)

**Chosen:**
- **Worker:** R2 bucket `iconator-icons`, binding `ICONS`, keys `{id}.svg`. The Worker reads the object; it does not embed SVGs.
- **WASM:** `{id}.svg` next to the demo (`../icons` by default). The host may point `iconBase` at any origin, including a public R2 custom domain.
- **Axum (`web-server`):** `ICONS_DIR/{id}.svg` on disk.

**Not chosen:** Embedding all 1000+ SVGs in the WASM or Worker binary. Cloudflare Images / transforms (assets are already SVG). Using Electric Fox blog or other product buckets.

**Why:** Embedding would dominate a ~40 KiB browser module (and a ~500 KiB Worker) and force a rebuild for any icon-only change. Serving from R2 or a static origin is cacheable. Same rationale as `ICONS_DIR` on `web-server`. Fixtures (`525`, `381`, `862`, `1054`) are enough for docs and tests; a full bucket sync is optional.

### Path handling and safety

**Chosen:**
- Replace original `file_name().unwrap()` / `extension().unwrap()` with `?` so missing names, extensionless files, empty paths, and root return `None` instead of panicking.
- String paths (browser and Worker have no `OsStr`). Normalise `\` to `/`. Skip `.` and empty segments. Reject `..`, NUL, empty, `/`, `.`, and paths longer than 4096 bytes.
- Native `get_icon_for_file` still accepts `impl AsRef<Path>` and converts with `to_str()` (FST keys are UTF-8; non-UTF-8 paths miss).
- HTTP maps shim failure to **400** `problem+json` and a valid miss to **404**. Numeric icon IDs only (`525`, not `0525`).
- Worker SVG keys are `{id}.svg` after that parse; there is no filesystem `canonicalize`.

**Why:** User-supplied paths must not panic the isolate or produce surprising lookups. There is no disk to escape, so `canonicalize` + prefix checks from Axum do not apply. Traversal is still rejected so behaviour stays predictable. This is stricter than Axum, which used `Path::file_name` and would look up `bar.rs` for `foo/../bar.rs`.

### Logging and errors

**Chosen:**
- **WASM:** `Option` (`undefined` in JS) for miss and invalid path. `console_error_panic_hook` so a Rust panic shows in the browser console. The host owns telemetry.
- **Worker:** RFC 7807 `application/problem+json` (`type`, `title`, `status`, `detail`) with the same `https://iconator.local/problems/...` URIs as Axum. JSON `console_log` lines with `request_id`, method, path, status, and latency. `x-request-id` from the inbound header or `cf-ray`. Wrangler `observability.enabled`. CORS `Access-Control-Allow-Origin: *`.

**Not chosen:** `tracing` inside the Worker isolate (the platform contract is `console_log` / Workers logs). Plain `env_logger`.

**Why:** Structured logs with request correlation are the minimum for an operated HTTP API. Problem+json is the Axum error contract, so clients can switch. A lookup *library* that returns `undefined` is the matching client-side contract. The WASM demo renders miss/invalid in the page.

### API documentation and contract

**Chosen:**
- **HTTP:** static `openapi/openapi.json` (Axum-compatible paths and schemas) at `GET /api-doc/openapi.json`. Native dispatch tests in `src/api.rs` lock JSON bodies. Playwright against `wrangler dev` and against the deployed Worker.
- **WASM:** `web/iconator.ts` plus table-driven lookup tests.

**Not chosen:** utoipa *inside* the Worker (would pull more of the HTTP stack onto wasm32). Pact. Swagger UI on this branch (`/docs` stays on `web-server`).

**Why:** The HTTP contract stays reviewable and matches Axum without generating OpenAPI at the edge. Snapshot-style assertions in `src/api.rs` cover success and problem+json. TypeScript declarations are the WASM contract.

Batch lookup (IDE sidebar): `POST /v1/icons/lookup` with a 256-entry cap and per-item results so one miss does not fail the tree. WASM hosts loop: `paths.map(lookupFile)`.

### Testing

**Chosen:**
- `rstest` for table-driven lookup and path-shim cases.
- Native HTTP dispatch tests in `src/api.rs` (Axum JSON / problem+json, no Workers runtime).
- Official Node.js Playwright (`@playwright/test` 1.66) in `e2e/`: WASM demo, Worker contract against `wrangler dev`, screenshots of the deployed Worker.
- Node stdlib static server (`e2e/static-server.mjs`) so WASM, JS, and local SVGs are same-origin.

**Not chosen:**
- `playwright-rs` — still pre-1.0, browsers managed through Cargo. Reviewers expect the Node toolchain.
- Pact — OpenAPI + dispatch tests + Playwright cover the contract.
- `wasm-bindgen-test` as the only browser suite — Playwright already loads the real demo, the real `.wasm`, and the real SVGs.

**Why:** Unit tests protect the pure lookup and the shim. Dispatch tests lock the HTTP shapes. Playwright verifies the running Worker and the running page the way a client would: health, lookup, SVG from R2, miss, invalid path.

### Deployment

**Chosen:**
- **Worker:** `wrangler deploy` to `*.workers.dev`; R2 binding for SVGs; optional `env.staging`. GitHub Actions CD uses `CLOUDFLARE_API_TOKEN` when present.
- **WASM:** `wasm-pack` output plus `icons/*.svg`, cached on a CDN. Optional public R2 origin via `iconBase` (custom domain; `*.r2.dev` is smoke-only).
- **Axum:** Docker on `web-server` (cargo-chef, non-root, compose e2e profile).

**Not chosen:** Kubernetes manifests on this branch. A Worker *proxy* in front of public R2 for the WASM demo (the Worker *is* the HTTP API; WASM can still use `iconBase`).

**Why:** The Worker is the lowest-ops HTTP shape. WASM stays zero-infra. Docker remains the portable HTTP artefact for environments outside Cloudflare.

### Alternatives considered for the overall shape

| Option | Verdict | Reason |
|---|---|---|
| Cloudflare Worker | **Delivered on this branch** | Recommended production HTTP: global latency, near-zero ops, same lookup. |
| WASM in the browser | **Delivered** | Pure static lookup; zero server cost, privacy, offline. Small path shim. |
| Conventional Axum server | Delivered on `web-server` | Meets the assignment; language-agnostic HTTP; easy to observe. Fallback outside Cloudflare. |
| Full Kubernetes manifests | Out of scope | Mentioned only as a next step for the Axum shape. |

**When to choose the Worker:** you want a public HTTP API with the lowest operational burden and the best global latency, and the service will remain a pure lookup.

**When to keep the other shapes:**
- **WASM:** browser extensions, offline, or zero-infrastructure clients.
- **Axum (`web-server`):** environments outside Cloudflare, or the original assignment delivery.

## HTTP API

Same routes and JSON shapes as the Axum service on `web-server`. Clients can switch without changes aside from the path-shim delta below.

| Method | Path | 200 body |
|---|---|---|
| GET | `/healthz` | `{"status":"ok"}` |
| GET | `/readyz` | `{"status":"ready"}` (maps loaded) |
| GET | `/v1/icons/file?path=` | `{kind,path,icon_id,svg_url}` |
| GET | `/v1/icons/folder?path=` | same, `kind: folder` |
| POST | `/v1/icons/lookup` | `{results:[...]}` cap 256, per-item misses |
| GET | `/v1/icons/{id}` | `{icon_id,svg_url}` |
| GET | `/v1/icons/{id}/svg` | `image/svg+xml` from R2 |
| GET | `/api-doc/openapi.json` | static OpenAPI |

Example match:

```json
{
  "icon_id": 525,
  "kind": "file",
  "path": "src/main.rs",
  "svg_url": "/v1/icons/525/svg"
}
```

404 and validation errors use `application/problem+json`:

```json
{
  "detail": "No icon mapping for unknown.nope",
  "status": 404,
  "title": "Icon not found",
  "type": "https://iconator.local/problems/not-found"
}
```

SVG: `Cache-Control: public, max-age=31536000, immutable` (IDs are stable). Axum on `web-server` used 86400.

Known deltas vs Axum:

- Path safety follows the WASM shim: `foo/../bar.rs` is **400**, not a lookup of `bar.rs`.
- OpenAPI is a static file; there is no Swagger UI (`/docs` stays on `web-server`).

## JavaScript API

| Function | Returns | Notes |
|---|---|---|
| `init({ moduleUrl?, iconBase? })` | `Promise<void>` | Loads the `.wasm`. Default `iconBase` is `../icons`. Equivalent of `/readyz`: maps are in the module. |
| `lookupFile(path)` | `number \| undefined` | `undefined` on miss or invalid path. |
| `lookupFolder(path)` | `number \| undefined` | Same. |
| `iconUrl(id, assetBase?)` | `string` | `{base}/{id}.svg`. Trailing slashes on the base are stripped. |
| `setIconBase(base)` | `void` | Switch local → R2 without reloading WASM. |

Type declarations: `web/iconator.ts`.

Native Rust (also used by `cargo test`):

```rust
pub fn get_icon_for_file(path: impl AsRef<Path>) -> Option<u64>;
pub fn get_icon_for_folder(path: impl AsRef<Path>) -> Option<u64>;
```

WASM exports `u32` (icon IDs fit). Example match in the demo: `src/main.rs` → `525` → `../icons/525.svg`.

### Path rules

Accepted: `src/main.rs`, `src\main.rs`, `C:/tmp/app.ts`, `./.github`, `package.json`.

Rejected (WASM: `undefined`, no throw; HTTP: 400 problem+json): empty string, `/`, `.`, `..`, any `..` component, embedded NUL, paths longer than 4096 bytes, non-UTF-8 native `Path`s.

Filename mappings win over extensions (`package.json` → 381, generic `other.json` → 284).

## SVG assets

Neither the WASM module nor the Worker embeds the ~1047 SVGs.

**WASM default:** serve `icons/{id}.svg` next to the demo (`iconBase` `../icons` from `web/index.html`).

**WASM optional R2:** set `iconBase` to a public bucket origin. Same keys: `{id}.svg`, `Content-Type: image/svg+xml`.

```js
await init({ iconBase: "https://icons.example.com" });
iconUrl(525); // https://icons.example.com/525.svg
```

The WASM demo also accepts `?iconBase=` and an “Icon asset base” field. Playwright and local development stay on `../icons`. CORS (`deploy/r2/cors.json`) is only needed if the host `fetch()`es SVG text. `<img src>` does not need CORS. For production public hosting, attach a **custom domain**; `*.r2.dev` is for smoke tests only.

**Worker:** the isolate reads `iconator-icons` via the `ICONS` binding. Lookup JSON does not need R2; only `GET /v1/icons/{id}/svg` does. Dedicated bucket — do not use `electricfox-blog-images` or `learn-cantonese-media`.

```bash
wrangler r2 bucket create iconator-icons
# Fixtures used by docs and tests (enough for lookup + SVG smoke):
for id in 525 381 862 1054; do
  wrangler r2 object put "iconator-icons/${id}.svg" --file "icons/${id}.svg" \
    --content-type image/svg+xml --remote
done
# Optional full set (~1047 files):
# ICONATOR_R2_BUCKET=iconator-icons ./deploy/r2/sync-icons.sh
```

`wrangler dev` uses the local R2 simulator. `./deploy/r2/seed-local.sh` uploads the same four fixtures with `--local`.

## Size

Measured from `wasm-pack build --target web --release --features wasm` and `worker-build --release --features worker`:

| Artefact | Size |
|---|---|
| Browser `iconator_bg.wasm` | 41 352 bytes (~40.4 KiB) |
| same, gzip | 23 735 bytes (~23.2 KiB) |
| Worker `build/index_bg.wasm` | 483 030 bytes (~472 KiB) |
| same, gzip | 194 205 bytes (~190 KiB) |
| Wrangler bundle | 507.39 KiB / gzip 200.30 KiB |
| filename FST | 6 497 bytes |
| extension FST | 5 073 bytes |
| folder FST | 2 864 bytes |

Release profile: `lto = true`, `opt-level = "z"`, `codegen-units = 1`. The Worker binary is larger because `workers-rs` includes the HTTP/R2 runtime.

Local `wrangler check startup`: 31.2 ms active / 42.0 ms window. Edge startup on the first `workers.dev` deploy: **4 ms**. Cache-hit lookups are single-digit milliseconds globally; R2 adds a few milliseconds on SVG miss.

## Productionisation

- Worker HTTP on Cloudflare (`workers.dev` today; custom domain later) plus WASM for zero-server clients.
- `/healthz` and `/readyz`; JSON logs with request IDs; static OpenAPI; CORS.
- Release WASM (`opt-level = "z"`, LTO) plus R2 SVGs; CDN cache. Version the `.wasm` like any other front-end asset (content hash or release path).
- `init()` failing is the WASM readiness signal; `/readyz` is the HTTP one.
- No secrets, no auth, no database. Runtime config is the R2 binding name. Wrangler OAuth / `CLOUDFLARE_API_TOKEN` are deploy-time only and are not committed.
- CI: `cargo fmt`, clippy `-D warnings`, `cargo test`, `wasm-pack` and `worker-build` with size print, Playwright against the WASM demo and against `wrangler dev` (Ubuntu 24.04, rust-toolchain 1.100.1, Node 22, Playwright 1.66 — same pins as `web-server`).
- Next steps: custom domain, WAF / rate-limit rule, OpenTelemetry-style export if logs are not enough, content-hashed WASM filenames, SRI. Axum on `web-server` remains the portable HTTP fallback (Docker, non-root, compose e2e).

## Out of scope

- Authentication / identity
- Dynamic or user-specific icon mappings
- Database of any kind
- Embedding SVGs in the WASM or Worker binary
- Changing FST generation or the path shim
- Kubernetes manifests (design discussion only)
- Secrets management machinery (none needed at runtime)
- Writing to `electricfox-blog-images` or `learn-cantonese-media`
- Enabling `wasm` and `worker` features in one build
- Cloudflare Images / image transforms (assets are already SVG)
- `playwright-rs` / Pact
- Merging Axum/Docker into this branch

## Running

```bash
# Native library + HTTP dispatch tests
cargo test
cargo clippy --all-targets -- -D warnings

# WASM (needs rustup target wasm32-unknown-unknown and wasm-pack)
wasm-pack build --target web --release --out-dir web/pkg --features wasm

# WASM demo (Node static server; /web, /web/pkg, /icons)
node e2e/static-server.mjs
# open http://127.0.0.1:8765/web/index.html

# Browser e2e (WASM demo)
cd e2e && npm ci && npx playwright install chromium && npx playwright test

# README WASM screenshots
npx playwright test tests/screenshots.spec.ts

# Worker
rustup target add wasm32-unknown-unknown
cargo install worker-build
npm install
./deploy/r2/seed-local.sh
npx wrangler dev --port 8787
cd e2e && npx playwright test --config playwright.worker.config.ts

# Live Worker demo page + README screenshots
# open http://127.0.0.1:8765/web/worker.html
cd e2e && WORKER_URL=https://iconator.electricfoxconsulting-10e.workers.dev \
  npx playwright test --config playwright.worker-screenshots.config.ts

# Deploy
npx wrangler deploy
```

Staging: `wrangler deploy --env staging`. Optional GitHub Actions CD uses `CLOUDFLARE_API_TOKEN` when present.

## Design note summary

Short record of the main decisions. Full reasoning is in the sections above.

### Libraries and frameworks

| Concern | Chosen | Alternatives considered | Why this one |
|---|---|---|---|
| HTTP delivery | **workers-rs** + **worker-build** | Axum/Docker (`web-server`), Axum-in-Worker `http` feature, TypeScript Worker | Same language as the maps; native R2; edge latency; Axum remains the portable fallback. |
| Browser delivery | **wasm-bindgen** + **wasm-pack** `--target web` | raw `cargo build --target wasm32-unknown-unknown` | Direct function calls; official JS glue. |
| Maps | **fst** (existing) | — | Already used by the library; compile-time maps, O(key) lookup, no runtime database. |
| Serialisation | **serde** / **serde_json** | — | Ubiquitous; same JSON field names as Axum. |
| Bindings | optional `wasm` / `worker` features | always-on wasm-bindgen, separate crates | Native `cargo test` stays an ordinary rlib. Features are mutually exclusive. |
| Panic hook | **console_error_panic_hook** | Default panic = silence | Demo, Worker, and hosts can see a Rust panic. |
| Allocator | Default | `wee_alloc` | `wee_alloc` is unmaintained. 40 KiB browser WASM is already small. |
| Logging (HTTP) | JSON `console_log` + Workers observability | tracing in the isolate, env_logger | Platform contract; request_id / method / path / status / ms match Axum TraceLayer fields. |
| Errors (HTTP) | RFC 7807 problem+json | ad-hoc JSON, empty 404 | Same URIs and bodies as `web-server`. |
| OpenAPI | static `openapi/openapi.json` | utoipa in the Worker, Pact | Contract matches Axum without generating docs at the edge. |
| Testing (unit) | **rstest** + `src/api.rs` dispatch tests | — | Table-driven lookup/path cases plus Axum-shaped HTTP bodies. |
| E2E | **Official Node Playwright** (`@playwright/test` 1.66) | playwright-rs, wasm-bindgen-test only | Mature tooling, official browsers, expected by reviewers. |
| Static server | **Node stdlib** (`e2e/static-server.mjs`) | python http.server, extra npm `serve` | Same-origin WASM + SVG; stack stays Rust + JS. |
| SVG host (HTTP) | **R2** binding `ICONS` on `iconator-icons` | disk `ICONS_DIR`, embed, other buckets | Edge-local reads; dedicated bucket. |
| SVG host (WASM default) | Local `icons/` | Embed in WASM | Demo, e2e, and offline stay zero-cloud. |
| SVG host (WASM optional) | Public R2 origin via `iconBase` | Worker proxy, Cloudflare Images | Same `iconUrl` contract; custom domain for production cache. |
| CLI / config | **wrangler.jsonc** | wrangler.toml | Matches other Electric Fox Workers; schema-backed. |

### Key design decisions

| Decision | Choice | Alternatives considered | Why |
|---|---|---|---|
| Persistence | None (pure in-memory FST) | SQLite, sled, Postgres, Redis, IndexedDB, D1 | Data is completely static and compile-time. No mutable state or user data. A database adds complexity for zero benefit. |
| Icon assets | Host-supplied `{id}.svg` (R2 binding or URL) | Embed all SVGs in the binary | ~1000 files; embedding bloats a 40 KiB module and forces rebuilds for icon-only changes. |
| Path safety | Hardened string shim (no unwraps, reject traversal / NUL / over-long) | Leave original Unix `OsStrExt` unwraps; Axum `file_name` reduction | Browser and Worker paths are strings. User-supplied paths must not panic or traverse. |
| Structure | Single crate, thin modules (`maps` / `path` / `lookup` / `api` / `wasm` / `worker`) | Monolithic `lib.rs`; duplicate lookup in the Worker | Matches `electric-api`, keeps the pure lookup reusable, stays easy to test and extend. |
| Deployment shape | Worker HTTP + WASM sibling | Containerised Axum only | Worker is the production HTTP API. WASM is zero-infra. Axum is the assignment/portable fallback. |
| Auth / secrets | None at runtime | — | Out of scope. Public icon metadata. Deploy uses Wrangler login / optional CI token. |
| `std` | Keep `std` | `no_std` | Target already has `std`; `fst` uses `std`. |

### Productionisation baseline

- Worker on `workers.dev` (custom domain later) plus release WASM and R2 SVGs.
- `/healthz`, `/readyz`, JSON logs with request IDs, static OpenAPI, CORS.
- CI: fmt, clippy, `cargo test`, wasm-pack, worker-build, Playwright (demo + Worker).
- No secrets at runtime.
- Next steps: custom domain, WAF rate limit, content-hashed WASM assets, SRI. Axum/Docker on `web-server` remains the portable HTTP fallback.

## Assignment context

Original brief (Mainmatter):

1. Implement a web server that allows users to query for file/folder icons over the network.
2. Write a short design/implementation note describing design choices and how you would productionize the service.

The original HTTP service plus that note is on **`web-server`**. This branch adds the recommended production HTTP shape (Cloudflare Worker) on top of the WASM library, re-using the same lookup. Keep Axum for environments outside Cloudflare.

Icons: [vscode-icons](https://github.com/vscode-icons/vscode-icons), CC-BY-4.0.
