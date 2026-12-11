# Made from docker/ssr.Dockerfile by scripts/railway-dockerfiles.mjs, for Railway, which refuses cache mounts.
# Don't edit: change docker/ssr.Dockerfile and run `npm run railway:dockerfiles`.

# Renders the public site's pages to HTML for the site service (SSR_URL). Its own file, rather than
# a stage of the main Dockerfile, because Railway and Render can't build a chosen stage.
# Build from the repository root: docker build -f docker/ssr.Dockerfile .

FROM node:26-bookworm-slim AS assets
WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund

COPY vite.config.ts tsconfig.json components.json Cargo.toml cms.modules.json cms.ui.json ./
COPY scripts/lib ./scripts/lib
COPY resources ./resources
COPY modules ./modules
RUN npm run build:ssr

# The bundle carries its own dependencies (Vite `ssr.noExternal`), so it needs only Node.
FROM node:26-bookworm-slim
WORKDIR /app
COPY --from=assets --chown=node:node /app/bootstrap/ssr ./bootstrap/ssr
RUN echo '{"type":"module"}' > package.json
ENV NODE_ENV=production
USER node
EXPOSE 13714
HEALTHCHECK --interval=15s --timeout=3s --start-period=5s --retries=3 \
    CMD node -e "fetch('http://127.0.0.1:13714/health').then(r => process.exit(r.ok ? 0 : 1), () => process.exit(1))"
CMD ["node", "bootstrap/ssr/ssr.js"]
