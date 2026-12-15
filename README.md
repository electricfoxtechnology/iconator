# Iconator (WASM)

Client-side file and folder icon lookup. The FST maps and lookup functions compile to WebAssembly; the host page or extension calls them directly. Given a path, you get a numeric icon ID. SVG assets stay outside the WASM module and are loaded from a static origin — local `icons/` by default, or optionally a Cloudflare R2 public URL.

Structured for maintainability and future growth, following the same compartmentalisation approach as `electric-api`: thin modules, a reusable lookup core, and a thin delivery layer on top.

The original assignment required a web server plus a short design note. That HTTP implementation lives on **`web-server`**. This document is the matching design record for the production alternative: the entire service as a client-side library, with the choices made, the alternatives rejected, and why.

```js
import { init, lookupFile, lookupFolder, iconUrl } from "./iconator.js";

await init(); // iconBase defaults to ../icons
lookupFile("src/main.rs");     // 525
lookupFile("package.json");    // 381 (filename map beats generic json)
lookupFolder("./.github");     // 862
iconUrl(525);                  // ../icons/525.svg
```

## Demo

Playwright screenshots of `web/index.html` (WASM loaded in Chromium, SVGs from local `icons/`).

![File lookup: src/main.rs → icon 525](docs/demo-file-rs.png)

![Filename mapping: package.json → icon 381](docs/demo-package-json.png)

![Folder lookup: .github → icon 862](docs/demo-folder-github.png)

![Miss: unknown extension → no icon](docs/demo-miss.png)

Regenerate with `cd e2e && npx playwright test tests/screenshots.spec.ts`.

## Architecture

```mermaid
flowchart LR
  P["Page / extension"] -->|"lookupFile / lookupFolder"| W["Iconator WASM<br/>pure FST lookup"]
  W -->|"iconUrl GET {id}.svg"| S["Static origin<br/>local icons/ or R2"]
```

```mermaid
flowchart LR
  J["iconator.js"] -->|"wasm-bindgen"| M["wasm.rs"]
  M -->|"lookup_file_str"| L["FST library<br/>maps, path, lookup"]
```

Context is the first diagram (page, WASM module, SVG origin). Container is the second (JS wrapper, wasm-bindgen exports, FST maps). HTTP siblings: Worker (`worker`) and Axum (`web-server`).

Single crate with `rlib` (native tests and reuse) plus `cdylib` (wasm-pack). The pure lookup remains a reusable library; the WASM and JS layers sit on top of it.

```
src/
  lib.rs          # module tree + re-exports
  maps.rs         # compile-time FST maps (filename, extension, folder)
  path.rs         # string normalisation; no filesystem
  lookup.rs       # get_icon_for_file / get_icon_for_folder (no panics)
  wasm.rs         # wasm-bindgen exports (feature = "wasm")
web/
  iconator.js     # init, lookupFile, lookupFolder, iconUrl, setIconBase
  iconator.ts     # TypeScript surface
  index.html      # demo
deploy/r2/        # optional SVG publish helpers
e2e/              # Playwright + Node static server
icons/{id}.svg    # host-supplied assets
```

The lookup never touches a filesystem. The browser has none. `path.rs` accepts a string, normalises separators, rejects junk and traversal, then looks up the last component in the filename / extension / folder maps. The JS wrapper stays thin: load WASM, call the two functions, build an SVG URL. That matches the `electric-api` split so the code stays easy to test and to extend without growing a single large file.

## Tech choices

### Delivery: WASM in the browser

**Chosen:** `wasm32-unknown-unknown` + `wasm-bindgen` + `wasm-pack --target web`, behind a `wasm` Cargo feature.

**Not chosen:**
- **Axum HTTP server** — delivered on `web-server`. Right shape for the assignment and for language-agnostic clients.
- **Cloudflare Worker (or similar edge)** — still an HTTP API, global low latency, near-zero ops. Strong if consumers must speak HTTP.
- **`no_std`** — extra work. `wasm32-unknown-unknown` already has `std`; `fst` uses `std`; filesystem APIs are unused.

**Why WASM:** The data is compile-time static (three `fst::Map` tables). Lookups are pure functions with no I/O after the maps load. No authentication, no user state, no side effects. Ideal for IDE-style sidebars, offline use, and privacy-sensitive environments. Framework throughput is irrelevant; there is no server.

Keep `std`. Add a small path shim. Export `lookupFile` / `lookupFolder`.

### Database: none

**Chosen:** Pure in-memory. The three `fst::Map` tables are built at compile time (`build.rs`) and embedded in the WASM module.

**Not chosen:** SQLite, sled, Postgres, Redis, IndexedDB, or any other store.

**Why:** The mapping is completely static. There is no mutable state, no user data, and no requirement to record queries or update icons at runtime. A database would add complexity and failure modes for zero benefit.

### Icon assets: host-supplied URLs

**Chosen:** SVGs stay as `{id}.svg` next to the demo (`../icons` by default). The host may point `iconBase` at any origin, including a Cloudflare R2 public bucket.

**Not chosen:** Embedding all 1000+ SVGs in the WASM binary.

**Why:** Embedding would dominate a ~40 KiB module and force a rebuild for any icon-only change. Serving from a static origin is cacheable, CDN-friendly, and keeps the compile-time artefact focused on the lookup tables. Same rationale as `ICONS_DIR` on `web-server`; the WASM host supplies the origin instead of the process supplying a directory.

### Path handling and safety

**Chosen:**
- Replace original `file_name().unwrap()` / `extension().unwrap()` with `?` so missing names, extensionless files, empty paths, and root return `None` instead of panicking.
- String paths only (browser has no `OsStr`). Normalise `\` to `/`. Skip `.` and empty segments. Reject `..`, NUL, empty, `/`, `.`, and paths longer than 4096 bytes.
- Native `get_icon_for_file` still accepts `impl AsRef<Path>` and converts with `to_str()` (FST keys are UTF-8; non-UTF-8 paths miss).

**Why:** User-supplied paths must not panic the process or produce surprising lookups. There is no filesystem to escape, so `canonicalize` + prefix checks from the HTTP service do not apply. Traversal is still rejected so behaviour stays predictable.

### Logging and errors

**Chosen:** Library returns `Option` (`undefined` in JS) for miss and invalid path. `console_error_panic_hook` on the `wasm` feature so a Rust panic shows in the browser console. The host owns any telemetry.

**Not chosen:** `tracing` in the WASM module, RFC 7807 `problem+json`.

**Why:** There is no request path and no operator. Structured logs and problem+json are the HTTP service’s contract. A lookup library that returns `undefined` is the matching client-side contract. The demo renders miss/invalid in the page.

### API documentation and contract

**Chosen:** Direct function calls. `web/iconator.ts` documents the JS surface. Native Rust: `get_icon_for_file` / `get_icon_for_folder` → `Option<u64>`.

**Not chosen:** OpenAPI, utoipa, Swagger UI, Pact, hand-written HTTP contract snapshots.

**Why:** There is no HTTP API on this branch. TypeScript declarations plus table-driven lookup tests are the contract. The HTTP OpenAPI document stays on `web-server`.

Batch lookup (IDE sidebar) is a host-side loop: `paths.map(lookupFile)`. The functions are pure and cheap; a dedicated batch export is unnecessary.

### Testing

**Chosen:**
- `rstest` for table-driven lookup and path-shim cases.
- Official Node.js Playwright (`@playwright/test` 1.66) in `e2e/` against the demo page.
- Node stdlib static server (`e2e/static-server.mjs`) so WASM, JS, and SVGs are same-origin.

**Not chosen:**
- `playwright-rs` — still pre-1.0, browsers managed through Cargo. Reviewers expect the Node toolchain.
- Pact — no HTTP contract here.
- `wasm-bindgen-test` as the only browser suite — Playwright already loads the real demo, the real `.wasm`, and the real SVGs.

**Why:** Unit tests protect the pure lookup and the shim. Playwright verifies the running page the way a host would: init, lookup, render SVG, miss, invalid path, optional R2-style `iconBase`. Visual screenshot of a rendered SVG is covered by asserting the `<img>` loads (`naturalWidth > 0`).

### Deployment: static assets

**Chosen:** `wasm-pack` output (`iconator_bg.wasm` + JS glue) plus `icons/*.svg`, cached on a CDN. Optional R2 public bucket with a custom domain for the SVGs.

**Not chosen:** Docker/Axum on this branch, Kubernetes manifests, a Worker proxy in front of R2.

**Why:** The artefact is already static. Docker remains the HTTP delivery on `web-server`. R2 custom domains sit on Cloudflare’s cache with zero egress. `r2.dev` is for smoke tests only (rate-limited, uncached).

### Alternatives considered for the overall shape

| Option | Verdict | Reason |
|---|---|---|
| WASM in the browser | **Delivered** | Pure static lookup; zero server cost, privacy, offline. Small path shim. |
| Conventional Axum server | Delivered on `web-server` | Meets the assignment; language-agnostic HTTP; easy to observe. Fallback for non-browser clients. |
| Cloudflare Worker (or similar edge) | Strong production option | Global low latency, near-zero ops, still an HTTP API. |
| Full Kubernetes manifests | Out of scope | Mentioned only as a next step for the HTTP shape. |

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

Rejected (`undefined`, no throw): empty string, `/`, `.`, `..`, any `..` component, embedded NUL, paths longer than 4096 bytes, non-UTF-8 native `Path`s.

Filename mappings win over extensions (`package.json` → 381, generic `other.json` → 284).

## SVG assets

The WASM binary does **not** embed the ~1047 SVGs.

**Default:** serve `icons/{id}.svg` next to the demo (`iconBase` `../icons` from `web/index.html`).

**Optional R2:** set `iconBase` to a public bucket origin. Same keys: `{id}.svg`, `Content-Type: image/svg+xml`.

```js
await init({ iconBase: "https://icons.example.com" });
iconUrl(525); // https://icons.example.com/525.svg
```

The demo also accepts `?iconBase=` and an “Icon asset base” field. Playwright and local development stay on `../icons`.

### Publishing icons to R2

1. Create a bucket (`wrangler r2 bucket create iconator-icons`).
2. For production, attach a **custom domain** (`https://icons.example.com`). The `*.r2.dev` URL is for smoke tests only.
3. Sync:

   ```bash
   ICONATOR_R2_BUCKET=iconator-icons ./deploy/r2/sync-icons.sh
   ```

4. CORS (`deploy/r2/cors.json`) is only needed if the host `fetch()`es SVG text. `<img src>` does not need CORS.
5. Point `iconBase` at the public origin.

This repository does not create buckets or upload objects. No Cloudflare credentials are required to build or test.

## Size

Measured from `wasm-pack build --target web --release --features wasm`:

| Artefact | Size |
|---|---|
| `iconator_bg.wasm` | 41 352 bytes (~40.4 KiB) |
| same, gzip | 23 735 bytes (~23.2 KiB) |
| filename FST | 6 497 bytes |
| extension FST | 5 073 bytes |
| folder FST | 2 864 bytes |

Release profile: `lto = true`, `opt-level = "z"`, `codegen-units = 1`.

## Productionisation

- Static WASM + JS + SVGs; cache perfectly on a CDN. R2 custom domain for SVG hosting.
- Version the `.wasm` like any other front-end asset (content hash or release path).
- No secrets, no auth, no database, no external services at runtime. `iconBase` is a public URL.
- `init()` failing is the readiness signal; there is no process to health-check.
- CI: `cargo fmt`, clippy `-D warnings`, `cargo test`, `wasm-pack` release build with size print, Playwright against the demo (Ubuntu 24.04, rust-toolchain 1.100.1, Node 22, Playwright 1.66 — same pins as `web-server`).
- Next steps if this were a long-lived library: content-hashed filenames, Subresource Integrity on the `.wasm`, tree-shaking unused FST maps for subset consumers. HTTP on `web-server` remains the fallback.

## Out of scope

- Authentication / identity
- Dynamic or user-specific icon mappings
- Database of any kind
- `playwright-rs`
- Pact
- Embedding SVGs in the WASM binary
- Kubernetes manifests (design discussion only)
- Secrets management machinery (none needed)
- Axum, Docker, OpenAPI, `/healthz` (those live on `web-server`)
- Creating or uploading to a live R2 bucket in this repo or in CI
- A Worker in front of R2 (public bucket + custom domain is enough)
- Cloudflare Images / image transforms (assets are already SVG)

## Running

```bash
# Native library
cargo test
cargo clippy --all-targets -- -D warnings

# WASM (needs rustup target wasm32-unknown-unknown and wasm-pack)
wasm-pack build --target web --release --out-dir web/pkg --features wasm

# Demo (Node static server; /web, /web/pkg, /icons)
node e2e/static-server.mjs
# open http://127.0.0.1:8765/web/index.html

# Browser e2e
cd e2e && npm ci && npx playwright install chromium && npx playwright test

# README demo screenshots
npx playwright test tests/screenshots.spec.ts
```

## Design note summary

Short record of the main decisions. Full reasoning is in the sections above.

### Libraries and frameworks

| Concern | Chosen | Alternatives considered | Why this one |
|---|---|---|---|
| Delivery | **wasm-bindgen** + **wasm-pack** `--target web` | Axum HTTP, Cloudflare Worker, raw `cargo build --target wasm32-unknown-unknown` | Direct function calls in the browser; official JS glue; HTTP stays on `web-server` for the assignment and non-browser clients. |
| Maps | **fst** (existing) | — | Already used by the library; compile-time maps, O(key) lookup, no runtime database. |
| Bindings | **wasm-bindgen** (optional `wasm` feature) | `wasm-bindgen` always on, separate crates | Native `cargo test` stays an ordinary rlib. |
| Panic hook | **console_error_panic_hook** | Default panic = silence in the console | Demo and hosts can see a Rust panic. |
| Allocator | Default | `wee_alloc` | `wee_alloc` is unmaintained. 40 KiB is already small. |
| Testing (unit) | **rstest** | — | Table-driven lookup and path-shim cases, same crate as `web-server`. |
| E2E | **Official Node Playwright** (`@playwright/test` 1.66) | playwright-rs, wasm-bindgen-test only | Mature tooling, official browsers, expected by reviewers. Exercises the real demo. |
| Static server | **Node stdlib** (`e2e/static-server.mjs`) | python http.server, extra npm `serve` | Same-origin WASM + SVG; stack stays Rust + JS. |
| SVG host (default) | Local `icons/` | Embed in WASM | Demo, e2e, and offline stay zero-cloud. |
| SVG host (optional) | **R2** public origin via `iconBase` | Worker proxy, Cloudflare Images | Same `iconUrl` contract; custom domain for production cache. |

### Key design decisions

| Decision | Choice | Alternatives considered | Why |
|---|---|---|---|
| Persistence | None (pure in-memory FST) | SQLite, sled, Postgres, Redis, IndexedDB | Data is completely static and compile-time. No mutable state or user data. A database adds complexity for zero benefit. |
| Icon assets | Host-supplied `{id}.svg` URLs | Embed all SVGs in the binary | ~1000 files; embedding bloats a 40 KiB module and forces rebuilds for icon-only changes. |
| Path safety | Hardened string shim (no unwraps, reject traversal / NUL / over-long) | Leave original Unix `OsStrExt` unwraps | Browser paths are strings. User-supplied paths must not panic or traverse. |
| Structure | Single crate, thin modules (`maps` / `path` / `lookup` / `wasm`), thin JS wrapper | Monolithic `lib.rs` | Matches `electric-api`, keeps the pure lookup reusable, stays easy to test and extend. |
| Deployment shape | Browser WASM + static SVGs | Containerised Axum, Cloudflare Worker | Zero infrastructure for a pure lookup. HTTP remains the assignment delivery and the fallback. |
| Auth / secrets | None | — | Out of scope. No external dependencies or credentials required at runtime. |
| `std` | Keep `std` | `no_std` | Target already has `std`; `fst` uses `std`. |

### Productionisation baseline

- Release WASM (`opt-level = "z"`, LTO) plus static SVGs; CDN/R2 cache.
- No process, no Docker on this branch; `init()` is readiness.
- CI: fmt, clippy, `cargo test`, wasm-pack, Playwright.
- No secrets.
- Next steps for a longer-lived library: content-hashed assets, SRI, optional map subsets. HTTP on `web-server` remains the language-agnostic fallback.

## Assignment context

Original brief (Mainmatter):

1. Implement a web server that allows users to query for file/folder icons over the network.
2. Write a short design/implementation note describing design choices and how you would productionize the service.

The HTTP service plus that note is on **`web-server`**. This branch is the production alternative called out in that note: the lookup is a client-side library. Keep the Axum service for environments that cannot run WASM and for non-browser clients.

Icons: [vscode-icons](https://github.com/vscode-icons/vscode-icons), CC-BY-4.0.
