# Multi-stage build with cargo-chef for dependency layer caching.

FROM rust:1.100.1 AS chef
RUN cargo install cargo-chef
WORKDIR /app

FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
COPY build.rs ./
COPY src ./src
COPY icons ./icons
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS cacher
COPY --from=planner /app/recipe.json recipe.json
COPY build.rs ./
COPY icons ./icons
RUN cargo chef cook --release --recipe-path recipe.json

FROM rust:1.100.1 AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY --from=cacher /app/target target
COPY --from=cacher /usr/local/cargo /usr/local/cargo
COPY build.rs ./
COPY src ./src
COPY icons ./icons
RUN cargo build --release --bin iconator

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd -r appuser \
    && useradd -r -g appuser appuser

WORKDIR /app
COPY --from=builder /app/target/release/iconator /app/iconator
COPY icons /app/icons
RUN chown -R appuser:appuser /app
USER appuser

ENV PORT=3000 \
    ICONS_DIR=/app/icons \
    LOG_FORMAT=json \
    RUST_LOG=info,iconator=debug

EXPOSE 3000
CMD ["/app/iconator"]
