# Made from Dockerfile by scripts/railway-dockerfiles.mjs, for Railway, which refuses cache mounts.
# Don't edit: change Dockerfile and run `npm run railway:dockerfiles`.

# One image, several services. APP_ROLE picks what a container serves:
#   site   public site + customer accounts      (shadcn-vue bundle)
#   admin  admin panel + staff sign-in           (Nuxt UI bundle)
# and the same binary runs `app migrate --force`, `app queue:work` and `app schedule:work`.
# docker/ssr.Dockerfile builds the small image that renders the public site's first HTML.
# Commands are whole (`app queue:work`, not `queue:work`), with no ENTRYPOINT, so a platform's
# start command means the same thing everywhere (deploy/ has configs for several).

# --- Frontend: both Vite bundles, plus the site's server-rendering bundle ------
FROM node:26-bookworm-slim AS assets
WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund

COPY vite.config.ts tsconfig.json components.json Cargo.toml cms.modules.json cms.ui.json ./
COPY scripts/lib ./scripts/lib
COPY resources ./resources
COPY modules ./modules
RUN npm run build:ssr

# --- Backend: release binary -------------------------------------------------
FROM rust:1.100.0-slim-bookworm AS server
WORKDIR /app

# .cargo/config.toml puts build-dir in each checkout (target/build); keep it on the cache mount here...
ENV CARGO_BUILD_BUILD_DIR=/app/target

COPY Cargo.toml Cargo.lock build.rs rustfmt.toml cms.modules.json cms.ui.json ./
COPY .cargo ./.cargo
COPY src ./src
COPY app ./app
COPY crates ./crates
COPY modules ./modules
COPY database ./database
# Compiled into the server: the accessibility module checks the site's template and theme colours.
COPY resources/views/site.html ./resources/views/site.html
COPY resources/css/site.css ./resources/css/site.css
COPY tests ./tests

RUN \
    cargo build --release --locked --features s3 \
    && cp target/release/crustalis /usr/local/bin/app

# --- Runtime ------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

# pg_dump for backups must be at least the server's major version, so it comes from the PostgreSQL
# apt repository rather than Debian's (which ships 15). The fonts draw link-preview images
# (modules/og_images/src/cards.rs): Inter, and IPA Gothic for Japanese.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl postgresql-common fonts-inter fonts-ipafont-gothic \
    && /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y \
    && apt-get install -y --no-install-recommends postgresql-client-19 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /app app

WORKDIR /app

COPY --from=server /usr/local/bin/app /usr/local/bin/app
# Everything in public/ (icons, robots.txt, images), then the built bundles on top.
COPY public ./public
COPY --from=assets /app/public ./public
COPY resources/views ./resources/views
COPY resources/lang ./resources/lang
# Installed modules' translations; their code is already in the binary and the built assets.
COPY modules ./modules
RUN mkdir -p storage/app/public storage/app/private/backups storage/logs && chown -R app:app storage

ENV APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    LOG_FORMAT=json \
    SCHEDULE_IN_SERVER=true \
    SERVER_HOST=0.0.0.0 \
    PORT=8000

# 8000 unless the platform sets `PORT` (Railway, Render, Fly, Cloud Run, Heroku...) or you set
# `SERVER_PORT`; the binary maps `PORT` to `SERVER_PORT` itself.
USER app
EXPOSE 8000

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${SERVER_PORT:-$PORT}/up" || exit 1

CMD ["app", "--quiet"]
