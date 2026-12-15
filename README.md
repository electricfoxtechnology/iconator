# Mainmatter Rust Assessment

> Please take no more than ~1 hour to complete this assignment. We’ll discuss your solutions in a call in a few days. Feel free to ask questions if the assignment is unclear at any point.

## Context

This repository contains a simple file-icon lookup library as may be used by IDEs for their project tree sidebar. `get_icon_for_file` and `get_icon_for_folder` accept a filepath and return the numeric ID of a corresponding icon if one is found. Each icon ID corresponds to an svg icon in `./icons`.

## Assignment

1. Implement a web server than allows users to query for file/folder icons over the network. 
2. Write a short (<= 1 page) design/implementation note describing:
  - Design choices and tradeoffs you made (high-level architecture, web server choice, libraries you picked etc.)
  - How you would productionize this service (deployment, observability, etc.)
  
Keep your audience in mind. We’re not interested in a perfect solution but one where we see your thought-process and working style in action.
  
You may add these notes at the end of this file if you wish.

## Running

```sh
cargo test
cargo run                          # http://127.0.0.1:3000/docs
cd e2e && npm ci && npx playwright test
docker compose up --build          # API on :3000
docker compose --profile e2e run --rm e2e
```

GitHub Actions CI on `web-server` runs `fmt`, Clippy, tests, Playwright, and a Docker image smoke test. CD pushes `ghcr.io/electricfoxtechnology/iconator` from `web-server` and `v*` tags.

`GET /v1/icons/file?path=src/main.rs` and `GET /v1/icons/folder?path=src` return a JSON icon id and `svg_url`. `GET /v1/icons/{id}/svg` serves the SVG.

## Design notes

Axum is the HTTP stack because of the Tower ecosystem: extractors, middleware, generated OpenAPI, and in-process `oneshot` tests. Throughput is not the interesting constraint here; a maintainable request pipeline is.

There is no database. Icon mappings are compile-time FST maps, so a lookup is an in-memory key walk. The ~1000 SVGs stay on disk next to the binary so an icon-only change does not force a rebuild and the image stays small.

The original library unwrapped `file_name` and `extension`, so HTTP input like `Makefile` or `/` could crash the process. Those paths now return `None` / 404. The lookup crate is still usable without the server.

The crate uses a thin module tree (handlers / service / DTOs / error / state) in the same shape as `electric-api`. That keeps the lookup library independent of HTTP, isolates unit and oneshot tests, and leaves a clear place for new endpoints without growing a single file.

The service is packaged with a multi-stage Docker build (cargo-chef for dependency caching, non-root runtime, SVGs copied beside the binary). Compose runs the API and official Playwright e2e together so local and CI share one artefact. JSON logs, request ids, `/healthz` + `/readyz`, and generated OpenAPI are the production baseline; next would be OpenTelemetry, a CDN/cache in front of SVGs, and rate limits at a gateway. A WASM/edge worker is a plausible alternative shape for a pure lookup, but a container is the simpler operational default.

Out of scope for this assignment: auth, identity, dynamic icon mappings, and an API gateway.
