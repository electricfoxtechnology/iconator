# Iconator Web Service

HTTP service that exposes the existing pure FST-based file and folder icon lookup library. Given a path it returns a numeric icon ID; it can also serve the corresponding SVG. Structured for maintainability and future growth, following the same compartmentalisation approach as `electric-api`.

The original assignment required a web server plus a short design note. This document expands that note into a full record of the choices made, the alternatives rejected, and why.

## Architecture

```mermaid
flowchart LR
  P["HTTP client"] -->|"GET/POST /v1/icons/..."| S["Iconator web service<br/>Axum + FST"]
```

```mermaid
flowchart LR
  A["Axum HTTP API"] -->|"lookup icon id"| L["FST library"]
  L -->|"ICONS_DIR/{id}.svg"| D["On-disk SVGs"]
```

Context is the first diagram (client to process). Container is the second (Axum, lookup maps, SVG files). Production HTTP sibling: Cloudflare Worker (`worker`). Zero-server sibling: WASM (`wasm`).

Single crate with `lib` + `bin`. The pure lookup remains a reusable library; the HTTP layer sits on top of it.

```
src/
  lib.rs                 # module tree only
  main.rs                # config, telemetry, bind, serve
  config.rs              # PORT, ICONS_DIR, LOG_FORMAT, limits; validates ICONS_DIR at startup
  telemetry.rs           # JSON / pretty tracing
  app.rs                 # router, middleware, OpenAPI
  error.rs               # shared RFC 7807 problem+json
  lookup/
    mod.rs
    maps.rs              # FST maps
    file.rs              # get_icon_for_file (no panics)
    folder.rs            # get_icon_for_folder (no panics)
  health/
  icons/
    mod.rs               # thin barrel: routes() + ApiDoc
    dtos.rs
    error.rs
    handlers.rs
    service.rs
    state.rs
```

Handlers stay thin. Business logic lives in the service. DTOs, errors, and state are separate. This matches the `electric-api` layout so the code remains easy to test and to extend without growing a single large file.

## Tech choices

### Web framework: Axum

**Chosen:** Axum 0.8 (with `tower-http`, `utoipa`, `serde`, `tokio`).

**Not chosen:**
- **Actix-web** — still actively maintained, but lower recent momentum and download volume than Axum. Axum sits in the Tokio organisation and aligns with the Tower/Hyper ecosystem used by most new Rust services.
- **tiny_http** (or other minimal servers) — smaller dependency surface, but far less ecosystem weight and more operational concerns to own yourself.

**Why Axum:** The workload is a trivial in-memory FST lookup. Framework throughput is not the constraint. Maintainability, ecosystem alignment, and long-term risk matter more. Axum gives extractors, Tower middleware, easy oneshot testing, and a large current user base. The same stack is already used in `electric-api`.

### Database: none

**Chosen:** Pure in-memory. The three `fst::Map` tables are built at compile time and embedded.

**Not chosen:** SQLite, sled, Postgres, Redis, or any other store.

**Why:** The mapping is completely static. There is no mutable state, no user data, and no requirement to record queries or update icons at runtime. A database would add complexity and failure modes for zero benefit. Analytics, if needed later, belong in logs or an external metrics system.

### Icon assets: on disk

**Chosen:** SVGs live on the filesystem (`ICONS_DIR/{id}.svg`). The binary stays small.

**Not chosen:** Embedding all 1000+ SVGs in the binary.

**Why:** Embedding would bloat the binary and force a rebuild for any icon-only change. Serving from disk is simple, cacheable, and keeps the compile-time artefact focused on the lookup tables.

### Path handling and safety

**Chosen:**
- Replace original `file_name().unwrap()` / `extension().unwrap()` with `and_then` / `?` so missing names, extensionless files, empty paths, and root return `None` instead of panicking.
- Prefer `OsStr::as_encoded_bytes()` for portability.
- Reject path traversal, over-long paths, NUL bytes, and non-numeric icon IDs before touching the filesystem.
- `canonicalize` + prefix check so the resolved SVG path must stay under `ICONS_DIR`.
- Validate `ICONS_DIR` exists and is a directory at startup.

**Why:** User-supplied paths must not be able to crash the process or escape the icons directory. This is a production prerequisite for any HTTP exposure of the original library.

### Logging and errors

**Chosen:**
- `tracing` + `tracing-subscriber` with `EnvFilter`.
- JSON output when `LOG_FORMAT=json` (default in Docker), pretty locally.
- `tower_http::trace::TraceLayer` + request ID so every log line carries `request_id`, method, path, status, and latency.
- Domain errors via `thiserror` mapped to RFC 7807 `application/problem+json`.
- `anyhow` only for bootstrap.

**Not chosen:** Plain `env_logger` / `fmt::init()` style logging.

**Why:** Structured logs with request correlation are the minimum needed for a service that will be operated. Problem+json gives a consistent error contract.

### API documentation and contract

**Chosen:** `utoipa` + Swagger UI. OpenAPI document generated from the code and snapshotted with `insta`.

**Not chosen:** Hand-written OpenAPI, Pact.

**Why:** The contract stays in sync with the implementation. Snapshotting the OpenAPI document plus representative success/error bodies gives a clear, reviewable HTTP contract without introducing another tool.

### Testing

**Chosen:**
- `rstest` for table-driven lookup cases.
- `insta` for OpenAPI, JSON response, and SVG snapshots.
- `tower` oneshot for in-process HTTP tests against the real `app()`.
- Official Node.js Playwright (`@playwright/test`) in a separate `e2e/` tree for out-of-process API tests.

**Not chosen:**
- `playwright-rs` — still pre-1.0, API settling, browsers managed through Cargo. Reviewers expect the Node toolchain and official Docker image for e2e.
- Pact — unnecessary given OpenAPI + insta + Playwright request tests.

**Why:** Unit tests protect the pure lookup. Oneshot tests cover handlers and routing without a full server. Contract snapshots lock the public API. Playwright verifies the running service (and the Docker image) end-to-end. Visual screenshot of a rendered SVG is optional; a content-type + status + size/hash check in Rust is sufficient.

### Deployment: Docker

**Chosen:** Multi-stage build using the cargo-chef pattern, non-root runtime user, SVGs copied into the image, `docker-compose.yml` with an `e2e` profile that uses the official Playwright image.

**Why:** Reproducible artefact, consistent local/CI environments, and a simple way to run the service + e2e tests together. Cargo-chef keeps dependency builds cached. Non-root is the baseline for any container that will be deployed.

### Alternatives considered for the overall shape

| Option | Verdict | Reason |
|---|---|---|
| Conventional Axum server | **Delivered** | Meets the assignment, straightforward, easy to observe and extend. |
| WASM in the browser | Strong alternative for production | Pure static lookup; zero server cost, privacy, offline. Needs a small portability shim for path handling. Better discussed than implemented for the brief. |
| Cloudflare Worker (or similar edge) | Strong production option | Global low latency, near-zero ops, still an HTTP API. Excellent if the service stays a pure lookup. |
| Full Kubernetes manifests | Out of scope | Mentioned only as a next step. |

## HTTP API

| Method | Path | Purpose |
|---|---|---|
| GET | `/healthz` | Process up |
| GET | `/readyz` | FST maps loaded |
| GET | `/v1/icons/file?path=` | File lookup → JSON |
| GET | `/v1/icons/folder?path=` | Folder lookup → JSON |
| POST | `/v1/icons/lookup` | Batch lookup (IDE sidebar use case) |
| GET | `/v1/icons/{id}` | Metadata |
| GET | `/v1/icons/{id}/svg` | `image/svg+xml` |
| GET | `/docs` | Swagger UI |
| GET | `/api-doc/openapi.json` | Generated contract |

Example match:

```json
{
  "kind": "file",
  "path": "src/main.rs",
  "icon_id": 525,
  "svg_url": "/v1/icons/525/svg"
}
```

404 and validation errors use `application/problem+json`. Batch requests return per-item results so one miss does not fail the whole tree. Batch size is capped.

## Productionisation

- Containerised, non-root, multi-stage build.
- JSON structured logs with request IDs.
- `/healthz` and `/readyz`.
- Generated OpenAPI.
- No secrets required (no auth, no database, no external services). Configuration is non-sensitive environment variables.
- Next steps if this were a long-lived service: OpenTelemetry traces, CDN/cache for the SVGs, gateway-level rate limiting. Edge or WASM deployment remains an attractive alternative shape for a pure lookup.

## Out of scope

- Authentication / identity
- Dynamic or user-specific icon mappings
- Database of any kind
- `playwright-rs`
- Pact
- Embedding SVGs in the binary
- Kubernetes manifests (design discussion only)
- Secrets management machinery (none needed)

## Running

```bash
# Local
cargo run

# Tests
cargo test

# Docker
docker compose up --build
docker compose --profile e2e up --build   # includes Playwright
```

## Design note summary

Short record of the main decisions for the assignment. Full reasoning is in the sections above.

### Libraries and frameworks

| Concern | Chosen | Alternatives considered | Why this one |
|---|---|---|---|
| Web framework | **Axum 0.8** (+ tower-http) | Actix-web, tiny_http | Maintainability and Tower/Hyper ecosystem alignment matter more than raw throughput for this workload. Axum is under the Tokio organisation, has the strongest current adoption, and matches the stack already used in `electric-api`. Actix remains viable but has lower recent momentum. tiny_http is lighter but requires owning more HTTP and operational concerns. |
| Async runtime | **tokio** | — | Standard companion to Axum; multi-threaded runtime. |
| Serialisation | **serde** | — | Ubiquitous, zero-cost, already the ecosystem default. |
| OpenAPI | **utoipa** + Swagger UI | Hand-written OpenAPI, Pact | Contract is generated from the code so it cannot drift. Snapshotting the document with insta gives a reviewable contract without a second tool. |
| Logging | **tracing** + tracing-subscriber | env_logger / plain fmt | Structured logs (JSON in Docker), EnvFilter, and easy request-id correlation via tower-http TraceLayer. Required for any service that will be operated. |
| Errors | **thiserror** (domain) + anyhow (bootstrap only) | — | Typed domain errors that map cleanly to RFC 7807 problem+json. anyhow kept out of the request path. |
| Lookup tables | **fst** (existing) | — | Already used by the library; compile-time maps, O(key) lookup, no runtime database. |
| Testing (unit / integration) | **rstest**, **insta**, **tower** oneshot | — | Table-driven cases, snapshot contracts, and in-process HTTP tests against the real router. |
| E2E | **Official Node Playwright** (`@playwright/test`) | playwright-rs | Mature tooling, official Docker image, expected by reviewers. playwright-rs is still pre-1.0 and manages browsers through Cargo. |
| Container | **Docker** (cargo-chef multi-stage, non-root) | — | Reproducible artefact, dependency caching, consistent local/CI. |

### Key design decisions

| Decision | Choice | Alternatives considered | Why |
|---|---|---|---|
| Persistence | None (pure in-memory FST) | SQLite, sled, Postgres, Redis | Data is completely static and compile-time. No mutable state or user data. A database adds complexity for zero benefit. |
| Icon assets | On disk (`ICONS_DIR`) | Embed all SVGs in the binary | ~1000 files; embedding bloats the binary and forces rebuilds for icon-only changes. |
| Path safety | Hardened (no unwraps, traversal checks, canonicalize + prefix) | Leave original library as-is | User-supplied paths must not panic the process or escape the icons directory. |
| Structure | Single crate, thin modules, handlers/service/dtos/error/state split | Monolithic `lib.rs` / `mod.rs` | Matches `electric-api`, keeps the pure lookup reusable, and stays easy to test and extend. |
| Deployment shape | Containerised Axum server | Browser WASM, Cloudflare Worker | Meets the assignment. WASM and edge are attractive production alternatives for a pure static lookup and are noted as such. |
| Auth / secrets | None | — | Out of scope. No external dependencies or credentials required. |

### Productionisation baseline

- Multi-stage non-root Docker image with SVGs copied alongside the binary.
- JSON structured logging with request IDs.
- `/healthz` and `/readyz`.
- Generated OpenAPI.
- Next steps for a longer-lived service: OpenTelemetry, CDN/cache for SVGs, gateway rate limiting. Edge or WASM remain viable alternative shapes.
