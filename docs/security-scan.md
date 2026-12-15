# OWASP ZAP scan

**Date:** 2026-12-08
**Tool:** OWASP ZAP 2.17.1 (`ghcr.io/zaproxy/zaproxy:stable`, Docker)
**Target:** a local build of commit `d6b74f8` against a copy of the demo database, `APP_DEBUG=false`, site on `:8030`, admin on `:8031`, reached from the container as `host.docker.internal`. Nothing remote was scanned.

## Scans

| Scan | Target | Kind |
| --- | --- | --- |
| Baseline | Public site `/` | Spider (3 min) + passive rules |
| Baseline | Admin `/login` | Spider (2 min) + passive rules |
| Full, signed in | Admin, as the demo admin | Automation Framework plan: 33 seeded GET routes and 7 JSON writes (pages, markdown preview, webhooks, menus, profile, locale), spider (116 URLs), active scan (all default rules, medium strength, ~10 min), passive rules |

How the signed-in scan worked: a session was opened with a normal login, and ZAP's replacer added its session cookie, `X-XSRF-TOKEN` and `Origin` to every request. The admin is an Inertia app whose links live in JSON props, so ZAP's spider found almost nothing by itself (a first `zap-full-scan.py` run reached a handful of URLs, then ZAP crashed in the browser-based DOM XSS rule). The seeded plan replaced it.

Left out of the active scan so it couldn't lock itself out or break the account: logout, password confirmation and change, two-factor, passkeys, account deletion, impersonation, backups and the scanning user's own record. The public site got the baseline scan only.

Raw reports aren't committed, because they hold session cookies and CSRF tokens.

## Alerts and verdicts

| ID | Alert | Risk | Where | Verdict |
| --- | --- | --- | --- | --- |
| 40018 | SQL Injection (boolean) | High | `POST /admin/pages` `tags[0]`; `PUT /settings/profile` `name`, `email` | **False positive.** Every query goes through the typed query builder with bound parameters. The only formatted SQL is `VACUUM INTO` for backups. The payloads `t OR 1=1 --` and `t AND 1=1 --` were saved verbatim as tag names. The response difference comes from app logic (new tag vs. existing slug, validation), not from SQL. |
| 10055 | CSP: `style-src 'unsafe-inline'` | Medium | Admin only | **Accepted risk.** Nuxt UI injects its colour variables in a runtime `<style>` tag. Scripts stay nonce-only with `'strict-dynamic'`, so inline styles can't run code. The public site's `style-src` is nonce-only and wasn't flagged. |
| 10098 | Cross-Domain Misconfiguration (`Access-Control-Allow-Origin: *`) | Medium | `GET /api/version` | **False positive / by design.** CORS is open only on `api/*`, with `credentials: false`. The API takes bearer tokens, so another origin can read only what it could already fetch without signing in. `/api/version` returns the framework version. |
| 90004 | Cross-Origin-Resource-Policy missing | Low | Site and admin, all responses | **Fixed.** Pages and JSON now send `Cross-Origin-Resource-Policy: same-origin`. Built assets, uploads, image sizes (`/img/…`) and Open Graph cards (`/og/…`) send `cross-origin`, because an asset CDN, feed readers and shared links load them from other origins. Test: `zap_90004_only_public_files_may_be_loaded_cross_origin` in `tests/kernel/security.rs`. |
| 90004 | Cross-Origin-Embedder-Policy missing | Low | Site and admin | **Accepted risk.** `require-corp` would block Turnstile, embeds and media CDNs that don't send CORP. The app doesn't use `SharedArrayBuffer` or other cross-origin-isolated APIs. COOP is already `same-origin`. |
| 10010 | Cookie No HttpOnly Flag | Low | `XSRF-TOKEN` | **False positive / by design.** The frontend must read this cookie to send it back as `X-XSRF-TOKEN`. The session cookie is HttpOnly. |
| 10096 | Timestamp Disclosure – Unix | Low | `/ja/pages/about` | **False positive.** The values (1796634783, 1796717087) are the demo pages' last-change times, which page addresses carry as cache-busters (e.g. the OG image's `?v=`). Public anyway. |
| 10109 | Modern Web Application | Info | — | Informational. |
| 10049 | Non-Storable / Storable and Cacheable Content | Info | Pages / `/build/assets/*` | **As intended.** Pages are `private, no-cache`. Content-hashed assets are `public, immutable`. |
| 10112 | Session Management Response Identified | Info | `laravel_session` | Informational. |
| 10104 | User Agent Fuzzer | Info | `POST /admin/menus` | Informational. Responses differed by user agent only through validation, and nothing was exposed. |

ZAP found no XSS (reflected or persistent), path traversal, remote file inclusion, command injection, SSRF, XXE or CSRF issues in the signed-in scan.

## Fixed

- **Cross-Origin-Resource-Policy** (`src/http/middleware/mod.rs`, `security_headers`): pages and JSON send `same-origin`, so other sites can't pull them in as `no-cors` resources (Spectre-style cross-origin reads). Built assets, uploads, `/img/…` and `/og/…` send `cross-origin`.

## Notes for the next scan

- Seed the admin's routes (e.g. from `laravel route:list`) instead of relying on ZAP's spider, which can't follow Inertia's JSON links.
- Turn off rule 40026 (DOM XSS) with `strength: "Off"` (capitalised; `off` is rejected), or give the container more memory, because the browser it launches killed one run.

## Dependency audits

CI's **Dependency audit** job runs on pull requests that change `Cargo.lock`, `package-lock.json` or `deny.toml` (`.github/workflows/pr.yml`), and in the full CI (`.github/workflows/ci.yml`, started by hand, and `npm run ci -- audit`):

- **Rust:** `cargo deny check advisories` against the RustSec database, through the pinned `EmbarkStudios/cargo-deny-action`. RustSec advisories carry no reliable severity, so any vulnerability that isn't ignored fails the job, whatever its severity. A crate going unmaintained fails only for direct dependencies.
- **npm:** `npm run audit` (`scripts/audit-npm.mjs`) runs `npm audit` and fails on any high or critical advisory.

Run them locally with `cargo deny check advisories` (after `cargo install cargo-deny --locked`) and `npm run audit`.

Ignored advisories have their reason next to them in `deny.toml` and in `scripts/audit-npm.mjs`. Remove an entry as soon as a fix is reachable.

| Advisory | Package | Why it doesn't apply |
| --- | --- | --- |
| RUSTSEC-2023-0071 (Marvin attack) | `rsa` 0.9, through `webauthn_rp` | It is a timing side channel in decryption and signing with an RSA private key. `webauthn_rp` only verifies RS256 passkey signatures with public keys, and this app never holds an RSA private key. No fixed `rsa` release exists. |
| RUSTSEC-2026-0387 | `crypto-bigint` 0.5, through `p256`/`p384` and `webauthn_rp` | Some constant-time operations can branch on secret values. Passkey checks only verify signatures with public keys and public data. The fix (0.7) can't be reached from the 0.13 elliptic-curve crates. |
| RUSTSEC-2026-0620 | `curve25519-dalek` 4.1, through `ed25519-dalek` and `webauthn_rp` | It gives wrong results on the AVX-512 backend, which 4.x only selects on nightly Rust. Releases build on stable. |
| RUSTSEC-2026-0194, RUSTSEC-2026-0195 | `quick-xml` 0.38, through `citationberg`, `hayagriva` and `typst` (the `pdf` module) | Hostile XML can make parsing slow or use a lot of memory. Typst reads XML through it only for citation styles, which only template code can ask for: staff with `pdf.manage` write that, and page text is escaped before it reaches Typst. `citationberg` 0.7.0, the latest, still pins 0.38; the app's own `quick-xml` is 0.42. |
| GHSA-mrhx-c7xc-m3w5 | `zod` <4.6.6, through `shadcn-vue` | It is only in the shadcn-vue CLI, a dev tool for adding components that is pinned by an override in `package.json`. It never ships in the site or admin bundles. |

## CSP violation reports

With the `csp_reports` module installed (it is by default), both services' Content-Security-Policy ends in `report-uri <APP_URL>/csp-reports; report-to csp`, with a matching `Reporting-Endpoints: csp="…"` header. Browsers report what the policy blocked there. Staff with `csp_reports.view` see the reports at Admin → CSP reports.

- A steady stream for one source usually means a legitimate origin is missing from the policy, such as a new embed or CDN.
- A burst on one page can mean injected markup.

Rules CSP-1 to CSP-5 are in [business-rules.md](business-rules.md); the tests are in `modules/csp_reports/tests/mod.rs`.
