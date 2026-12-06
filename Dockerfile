# syntax=docker/dockerfile:1

# ─── Frontend ─────────────────────────────────────────────────────────────────
FROM node:22-alpine AS web

WORKDIR /build/web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

# ─── Backend ──────────────────────────────────────────────────────────────────
FROM rust:1-bookworm AS server

WORKDIR /build

# Manifestes d'abord pour profiter du cache de dépendances.
COPY Cargo.toml Cargo.lock ./
COPY crates/cloudware-core/Cargo.toml crates/cloudware-core/Cargo.toml
COPY crates/cloudware-server/Cargo.toml crates/cloudware-server/Cargo.toml
COPY crates/cloudware-sdk/Cargo.toml crates/cloudware-sdk/Cargo.toml

RUN mkdir -p crates/cloudware-core/src crates/cloudware-server/src crates/cloudware-sdk/src \
    && printf 'pub fn _placeholder() {}\n' > crates/cloudware-core/src/lib.rs \
    && printf 'fn main() {}\n' > crates/cloudware-server/src/main.rs \
    && printf 'pub fn _placeholder() {}\n' > crates/cloudware-sdk/src/lib.rs \
    && cargo build --release -p cloudware-server \
    && rm -rf crates/cloudware-core/src crates/cloudware-server/src crates/cloudware-sdk/src

COPY crates/ ./crates/
# The server embeds the console at compile time: the real Vite bundle must exist
# before this cargo build, otherwise the placeholder is compiled instead.
COPY --from=web /build/web/dist ./web/dist
RUN touch crates/cloudware-core/src/lib.rs crates/cloudware-server/src/main.rs \
    && cargo build --release -p cloudware-server

# ─── Runtime ──────────────────────────────────────────────────────────────────
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /app --shell /usr/sbin/nologin cloudware

WORKDIR /app

COPY --from=server /build/target/release/cloudware /usr/local/bin/cloudware

RUN mkdir -p /app/data /app/data/uploads \
    && chown -R cloudware:cloudware /app

USER cloudware

ENV CW_BIND=0.0.0.0:8080 \
    CW_DATA_DIR=/app/data \
    CW_DATABASE_URL=sqlite:///app/data/cloudware.db \
    CW_PUBLIC_URL=http://localhost:8080 \
    CW_CAPTCHA_SEND_IP=false \
    CW_STORE_IP_HASHES=true \
    CW_ALLOW_PRIVATE_WEBHOOKS=false \
    RUST_LOG=info

VOLUME ["/app/data"]
EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/healthz || exit 1

ENTRYPOINT ["cloudware"]
