# syntax=docker/dockerfile:1.7
#
# One image, several services. APP_ROLE picks what a container serves:
#   site   public site + customer accounts      (shadcn-vue bundle)
#   admin  admin panel + staff sign-in           (Nuxt UI bundle)
# and the same binary runs `migrate --force`, `queue:work` and `schedule:work`.
# A second, small image (target `ssr`) renders the public site's first HTML on the server.

# --- Frontend: both Vite bundles, plus the site's server-rendering bundle ------
FROM node:26-bookworm-slim AS assets
WORKDIR /app

COPY package.json package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci --no-audit --no-fund

COPY vite.config.ts tsconfig.json components.json Cargo.toml cms.modules.json ./
COPY scripts/lib ./scripts/lib
# The icons editors may pick in content: the build bundles them (vite.config.ts).
COPY src/support/content_icons.json ./src/support/content_icons.json
COPY resources ./resources
COPY modules ./modules
RUN npm run build:ssr

# --- SSR: renders the public site's pages for the site container ---------------
# The bundle carries its own dependencies (Vite `ssr.noExternal`), so it needs only Node.
FROM node:26-bookworm-slim AS ssr
WORKDIR /app
COPY --from=assets --chown=node:node /app/bootstrap/ssr ./bootstrap/ssr
RUN echo '{"type":"module"}' > package.json
ENV NODE_ENV=production
USER node
EXPOSE 13714
HEALTHCHECK --interval=15s --timeout=3s --start-period=5s --retries=3     CMD node -e "fetch('http://127.0.0.1:13714/health').then(r => process.exit(r.ok ? 0 : 1), () => process.exit(1))"
CMD ["node", "bootstrap/ssr/ssr.js"]

# --- Backend: release binary -------------------------------------------------
FROM rust:1-slim-bookworm AS server
WORKDIR /app

# .cargo/config.toml puts build-dir in each checkout (target/build); keep it on the cache mount here...
ENV CARGO_BUILD_BUILD_DIR=/app/target

COPY Cargo.toml Cargo.lock build.rs rustfmt.toml cms.modules.json ./
COPY .cargo ./.cargo
COPY src ./src
COPY app ./app
COPY crates ./crates
COPY modules ./modules
COPY database ./database
# Image presets are shared with the frontends and compiled into the server.
COPY resources/js/shared/image-presets.json ./resources/js/shared/image-presets.json
COPY tests ./tests

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/laravel-rust-cms /usr/local/bin/app

# --- Runtime ------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

# pg_dump for backups must be at least the server's major version, so it comes from the PostgreSQL
# apt repository rather than Debian's (which ships 15). The fonts draw link-preview images
# (src/support/og_images.rs): Inter, and IPA Gothic for Japanese.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl postgresql-common fonts-inter fonts-ipafont-gothic \
    && /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y \
    && apt-get install -y --no-install-recommends postgresql-client-19 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /app app

WORKDIR /app

COPY --from=server /usr/local/bin/app /usr/local/bin/app
COPY --from=assets /app/public ./public
COPY public/favicon.ico ./public/favicon.ico
COPY resources/views ./resources/views
COPY resources/lang ./resources/lang
# Installed modules' translations; their code is already in the binary and the built assets.
COPY modules ./modules
RUN mkdir -p storage/app/public storage/app/private/backups storage/logs && chown -R app:app storage

ENV APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    SERVER_HOST=0.0.0.0 \
    PORT=8000

# 8000 unless the platform sets `PORT` (Railway, Render, Fly, Cloud Run, Heroku...) or you set
# `SERVER_PORT`; the binary maps `PORT` to `SERVER_PORT` itself.
USER app
EXPOSE 8000

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${SERVER_PORT:-$PORT}/up" || exit 1

ENTRYPOINT ["app"]
