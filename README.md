# Iconator (WASM)

Client-side file and folder icon lookup. The FST maps and lookup functions compile to WebAssembly; the host page or extension calls them directly. There is no server to run, scale, or secure.

Given a path, you get a numeric icon ID. SVG assets stay outside the WASM module and are loaded from a static origin — local `icons/` by default, or optionally a Cloudflare R2 public URL.

```js
import { init, lookupFile, lookupFolder, iconUrl } from "./iconator.js";

await init(); // iconBase defaults to ../icons
lookupFile("src/main.rs");     // 525
lookupFile("package.json");    // 381 (filename map beats generic json)
lookupFolder("./.github");     // 862
iconUrl(525);                  // ../icons/525.svg
```

## Why WASM

- The data is compile-time static (three `fst::Map` tables, **14.4 KB** combined).
- Lookups are pure functions with no I/O after the maps are loaded.
- No authentication, no user state, no side effects.
- Fits IDE-style sidebars, offline use, and privacy-sensitive environments.

The HTTP service on the `web-server` branch remains the language-agnostic API and the assignment delivery. This branch is the zero-server production shape of the same library.

## Architecture

```
src/lookup.rs  get_icon_for_file / get_icon_for_folder   (native Path API)
src/path.rs    string normalisation (separators, traversal)
src/maps.rs    embedded FST tables from build.rs
src/wasm.rs    wasm-bindgen: lookupFile / lookupFolder
web/iconator.js   init, iconUrl, setIconBase
web/index.html    demo
icons/{id}.svg    host-supplied assets (local or R2)
```

Handlers never touch a filesystem. The browser has none. The path shim accepts a string, normalises `\` to `/`, rejects NUL, over-long paths, and `..` components, then looks up the last component in the filename / extension / folder maps.

## JS / TS API

| Function | Returns | Notes |
|---|---|---|
| `init({ moduleUrl?, iconBase? })` | `Promise<void>` | Loads the `.wasm`. Default `iconBase` is `../icons`. |
| `lookupFile(path)` | `number \| undefined` | `undefined` on miss or invalid path. |
| `lookupFolder(path)` | `number \| undefined` | Same. |
| `iconUrl(id, assetBase?)` | `string` | `{base}/{id}.svg`. Trailing slashes on the base are stripped. |
| `setIconBase(base)` | `void` | Switch local → R2 without reloading WASM. |

Type declarations: `web/iconator.ts`.

### Path rules

Accepted: `src/main.rs`, `src\main.rs`, `C:/tmp/app.ts`, `./.github`, `package.json`.

Rejected (`undefined`, no throw): empty string, `/`, `.`, `..`, any `..` component, embedded NUL, paths longer than 4096 bytes, non-UTF-8 (native `Path` that is not UTF-8).

Filename mappings win over extensions (`package.json` → 381, not generic JSON 284).

## SVG assets

The WASM binary does **not** embed the ~1047 SVGs. That would dominate the bundle; the maps are already compact.

**Default:** serve `icons/{id}.svg` next to the demo (`iconBase` `../icons` from `web/index.html`).

**Optional R2:** set `iconBase` to a public bucket origin. Same keys: `{id}.svg`, `Content-Type: image/svg+xml`.

```js
await init({ iconBase: "https://icons.example.com" });
iconUrl(525); // https://icons.example.com/525.svg
```

The demo also accepts `?iconBase=` and an “Icon asset base” field. Playwright and local development stay on `../icons`.

### Publishing icons to R2

1. Create a bucket (`wrangler r2 bucket create iconator-icons`).
2. For production, attach a **custom domain** (`https://icons.example.com`). The `*.r2.dev` URL is for smoke tests only (rate-limited, not cached).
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

## Build, run, test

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
```

## When to choose this

- The consumer is a browser extension, web IDE, or static site.
- Operational cost and latency must be minimised.
- Offline or air-gapped use is required.
- You want zero infrastructure for a pure lookup.

## When to keep the HTTP service (`web-server`)

- You need a language-agnostic HTTP API.
- Non-browser clients (desktop tools, other services) must call it.
- You want centralised logging or future dynamic mappings.

Keep the Axum service as a fallback for environments that cannot run WASM.

## Production notes

- **Caching / CDN:** the `.wasm` file and SVGs are immutable static assets. An R2 custom domain sits on Cloudflare’s cache.
- **Versioning:** treat `iconator_bg.wasm` like any other front-end asset (content hash in the filename, or a release path).
- **Fallback:** HTTP on `web-server` for non-browser clients.
- **Bundle size:** the three maps are already tiny. Tree-shaking unused maps is a later lever if a consumer only needs files or only folders.
- **Security:** no server-side attack surface. Path validation still rejects traversal and junk so lookup behaviour stays predictable.

## Design choices

| Concern | Chosen | Alternatives | Why |
|---|---|---|---|
| Delivery | WASM in the browser | Axum HTTP (`web-server`), Cloudflare Worker | Pure static lookup; zero ops; offline. HTTP stays for the assignment and non-browser clients. |
| `std` | Keep `std` | `no_std` | `wasm32-unknown-unknown` has `std`. `fst` uses `std`. Filesystem APIs are unused. |
| Crate | One crate, `rlib` + `cdylib`, `wasm` feature | Workspace / separate crates | Native tests stay ordinary. `wasm-pack` gets a cdylib. |
| Paths | String shim | `std::path` in the export | Browser paths are strings. `OsStrExt` is Unix-only and would not compile. |
| SVGs | Host-supplied URLs | Embed in WASM | ~1047 files would dwarf a 40 KiB module. |
| Default SVG host | Local `icons/` | R2 always-on | Demo, e2e, and offline stay zero-cloud. |
| Optional SVG host | R2 public origin via `iconBase` | Worker proxy, Cloudflare Images | Same `iconUrl` contract; custom domain for production cache. |
| Allocator | Default | `wee_alloc` | `wee_alloc` is unmaintained. 40 KiB is already small. |
| Tests | `rstest` + Playwright | `wasm-bindgen-test` only | Native table-driven cases cover the shim; Playwright covers the demo page. |

## Assignment context

Original brief (Mainmatter): implement a web server in front of this lookup library, plus a short design note. That implementation lives on **`web-server`**. This branch is the production alternative called out in that design note: the lookup is a client-side library, not a service.

Icons: [vscode-icons](https://github.com/vscode-icons/vscode-icons), CC-BY-4.0.
