---
name: cms-verify
description: The checklist to run before calling a change to this CMS done (format, lint, tests, generated types and routes, translations, SSR build) plus how to check it in a browser with demo data. Use at the end of every change, and when CI fails.
---

# Verifying a change

Run `npm run ci` before merging: it's CI, run locally (`scripts/ci.mjs`; on GitHub, pull requests run only the fast part, without the browser tests, and the whole of it runs by hand). `npm run ci -- rust frontend` runs only the jobs you name, `--full` adds the scaffold, preset, UI kit and registry checks, and after a failure `npm run ci -- --failed` reruns only the jobs that failed. Where Docker runs, the `rust` job tests on PostgreSQL (`npm run test:postgres` by hand). On Windows set `CARGO_TARGET_DIR=target/test` so a running dev server's exe lock doesn't block the build. The steps, to run one at a time:

```sh
cargo fmt --check
cargo clippy --all-targets --target-dir target/test      # warnings fail CI
cargo test --target-dir target/test
npm run types:generate && npm run routes:generate         # then: git status must show no changes you didn't commit
npm run check                                             # lint + format (npm run check:fix to fix)
npm run types:check
npm run translations:check
npm run build:ssr
npm run test:e2e                                          # browser tests on the production build (stop npm run dev first)
```

If CI fails but local passes, suspect `.env`: CI copies `.env.example`, so a test that relies on your local settings will differ. Set the setting in the test.

## Checking in a browser

1. Use a separate database so you don't touch the user's: `DATABASE_URL=sqlite://storage/app/demo.sqlite?mode=rwc`, then `migrate` and `db:seed demo` (password in `database/seeders/demo.rs`) with that URL.
2. Start site and admin from a copy of the built exe on spare ports, e.g. site `APP_ROLE=site SERVER_PORT=8030 APP_URL=http://127.0.0.1:8030` and admin `APP_ROLE=admin SERVER_PORT=8031 APP_URL=http://localhost:8031`, with `REQUIRE_STAFF_2FA=false`. Add `INERTIA_SSR=true` and `node bootstrap/ssr/ssr.js` to test server rendering, and `reverb:start` on a spare port for realtime.
3. With `APP_DEBUG=false` the server reads the Vite manifest at startup: restart after `npm run build`.
4. Check: the page renders, no console errors (CSP and hydration warnings show there), server-rendered HTML has the content and title (`curl`), and both languages (`EN`/`JA` switcher).
5. Stop everything you started and leave `public/hot` pointing at the user's Vite server (or absent) when done.

## Don'ts

- Don't commit `.env`, `docker/compose.env` or `public/hot`.
- Don't commit or push unless the user asked.
- Don't leave Docker stacks or servers running on the user's dev ports (8000, 8001, 8080, 5173): they intercept their requests.
