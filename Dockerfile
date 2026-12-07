# syntax=docker/dockerfile:1.7
#
# One image, several services. APP_ROLE picks what a container serves:
#   site   public site + customer accounts      (shadcn-vue bundle)
#   admin  admin panel + staff sign-in           (Nuxt UI bundle)
# and the same binary runs `migrate --force`, `queue:work` and `schedule:work`.

# --- Frontend: both Vite bundles --------------------------------------------
FROM node:24-bookworm-slim AS assets
WORKDIR /app

COPY package.json package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci --no-audit --no-fund

COPY vite.config.ts tsconfig.json components.json ./
COPY resources ./resources
RUN npm run build

# --- Backend: release binary -------------------------------------------------
FROM rust:1-slim-bookworm AS server
WORKDIR /app

# .cargo/config.toml moves build-dir into CARGO_HOME for local caching; keep it on the cache mount here...
ENV CARGO_BUILD_BUILD_DIR=/app/target

COPY Cargo.toml Cargo.lock build.rs rustfmt.toml ./
COPY .cargo ./.cargo
COPY src ./src
COPY database ./database
COPY tests ./tests

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/laravel-rust-cms /usr/local/bin/app

# --- Runtime ------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

# pg_dump for backups must be at least the server's major version, so it comes from the PostgreSQL
# apt repository rather than Debian's (which ships 15).
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl postgresql-common \
    && /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y \
    && apt-get install -y --no-install-recommends postgresql-client-17 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /app app

WORKDIR /app

COPY --from=server /usr/local/bin/app /usr/local/bin/app
COPY --from=assets /app/public ./public
COPY public/favicon.ico ./public/favicon.ico
COPY resources/views ./resources/views
COPY resources/lang ./resources/lang
RUN mkdir -p storage/app/public storage/app/private/backups storage/logs && chown -R app:app storage

ENV APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000

USER app
EXPOSE 8000

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8000/up || exit 1

ENTRYPOINT ["app"]
