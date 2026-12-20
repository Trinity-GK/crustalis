# OWASP ZAP scan

Two scans so far: the latest first, then the first one (2026-12-08), whose verdicts the latest reuses where an alert came back.

## Latest scan: 2026-12-15

**Tool:** OWASP ZAP 2.17.1 (the cross-platform release, run headless with the Automation Framework; no Docker).
**Target:** the e2e demo build of commit `31d4717d`, site on `http://127.0.0.1:8070`, admin on `http://localhost:8071`, signed in as the demo customer on the site and the demo admin on the admin. Nothing remote was scanned.

**How:** a script signed both in, then seeded 190 requests: every GET route from the route list with real ids filled in, plus the member and staff forms (profile, submissions, feedback, API tokens, comments, bookings, event sign-ups, newsletter). ZAP's replacer added each host's cookies, `X-XSRF-TOKEN` and `Origin`. Then came a 3-minute spider per host (264 and 335 URLs), the passive rules, and the default active rules for 15 minutes per host. The same actions as last time were left out (sign-out, password, two-factor, passkeys, account deletion, impersonation, backups).

**Alerts:** nothing new that's real.

| ID | Alert | Where | Verdict |
| --- | --- | --- | --- |
| 40018 | SQL Injection (boolean) | `POST /feedback/pages/{id}/answers` `note`, `POST /settings/api-tokens` `name`, `PUT /settings/profile` `email` | **False positive**, as before. There's no SQL built from text anywhere (checked again). The answers differ because these forms keep state: one feedback answer per visitor, a token limit, an address already taken. |
| 10098 | Cross-Domain Misconfiguration | `/api/*` | **By design**, as before. |
| 10055, 10010, 10096, 10112, 10104, 10109 | CSP notices, `XSRF-TOKEN` not HttpOnly, timestamps, session, user agents | Site and admin | As before. |
| 10106 | HTTP Only Site | Admin | **Not applicable.** The demo runs on plain HTTP; deployments are HTTPS with HSTS. |
| 10031 | User Controllable HTML Element Attribute | `/bookings/{service}?from=&slot=`, `/events?at=`, `/search?q=` | **False positive.** Vue escapes the values. Probing each with `"><script>`, `" onmouseover=` and `<img onerror>` showed them escaped or still URL-encoded. |
| 10027 | Suspicious Comments | `/sw.js` | **False positive.** The word "from" in a comment. |

No server error came back during the scan.

**Review by hand.** ZAP can't see who may do what, so the code and the running demo were also checked for broken access control and for abuse of what the site does on its own behalf. Fixed in 2.3.2, each with a test:

- **IDOR:** `/img/{id}/…` took the media id, so anyone could walk the ids and fetch images nobody had published, members' pictures waiting for review among them. New images are addressed by their upload's random directory name (IMAGE-7).
- **SSRF:** web-push subscriptions took any `https://` address, and the site posted to it on every new post. Private and internal addresses are refused, and pushes go through the public-only resolver without redirects.
- **Two-factor bypass:** staff signed in with only their password (owing their passkey) could make a personal API token. Tokens now need the second factor, as MCP and OAuth tokens already did (API-1).
- **Open redirect:** `/oauth/authorize` sent malformed requests back to a self-registered app's address before any consent. Those now get the refusal page (OAUTH-2).
- **Scope widening:** an app staff registered for the API could still be connected to MCP with full access. It gets only the MCP scopes staff allowed it (OAUTH-4).
- **Secret exfiltration:** staff with `settings.manage` could point the AI module at their own server and be sent the stored API key. Changing where a module's key goes needs it entered again (AI-10).
- **Lasting access:** the private bookings calendar address, with customers' names, emails and notes, couldn't be withdrawn. Staff can make a new one (BOOK-6).
- **Inbox flooding:** forms that email a typed address send at most 3 an hour to one address (AUTH-16).
- **Memory exhaustion:** a shared editing session took a few bytes whose leading count claimed billions of entries, and the Yjs decoder set aside gigabytes for them before failing. Counts larger than the data are refused first (COEDIT-3).
- **Approval bypass:** a writer who started a shared document could start it with their own content, and a publisher saving it live wasn't warned. Starting it now counts as changing it (COEDIT-4).
- **Cross-site actions:** a plugin's admin screen or overview card could email or put calls off on a plain `GET`, which a link on another site can make a staff member's browser send. Only its forms and buttons can now, and a plugin keeps at most 100,000 records per site (PLUGIN-10, PLUGIN-16).
- **Email links:** sign-in, reset and admin links on a second site named and opened the wrong site (2.3.1 follow-up; see the changelog).

Checked and sound: member-to-member access (entries, pictures, tokens, sessions, passkeys, connected apps), drafts through every public route (PDF, share cards, feedback, API, search), private broadcast channels, all 287 admin routes for a writer and an editor, role and per-site role grants, impersonation tokens, session ids on sign-in, sign-in timing, social sign-in linking, OAuth codes, PKCE and refresh tokens, API site scoping and field writes, MCP tools, imports (zip paths, XML entities, downloads), PDF typesetting, the response and content caches, HTML sanitizing (pages, comments, submissions), spreadsheet formulas in exports, SVG and oversized image uploads, backup names, signed email tracking links, and preview links.

**Accepted risks:**

- Sign-up says when an address already has an account. Hiding it would need a different sign-up flow; the form allows 10 tries an hour per visitor.
- Staff with `settings.manage` choose the AI service's and the Photon geocoder's address, which may be on a private network (a local Ollama or Photon). Answers aren't shown, only used.
- Plugin page sections run on every view of a page, uncached, within an overview card's budget; a visitor's plugin pages are limited to 60 requests a minute. A plugin's code is trusted by the admin who switches it on.
- An admin link with `?site=` moves staff to that site in the admin, if they work on it. A link on another site can do that too; the admin always shows which site is open.

## First scan: 2026-12-08

**Tool:** OWASP ZAP 2.17.1 (`ghcr.io/zaproxy/zaproxy:stable`, Docker)
**Target:** a local build of commit `d6b74f8` against a copy of the demo database, `APP_DEBUG=false`, site on `:8030`, admin on `:8031`, reached from the container as `host.docker.internal`. Nothing remote was scanned.

### Scans

| Scan | Target | Kind |
| --- | --- | --- |
| Baseline | Public site `/` | Spider (3 min) + passive rules |
| Baseline | Admin `/login` | Spider (2 min) + passive rules |
| Full, signed in | Admin, as the demo admin | Automation Framework plan: 33 seeded GET routes and 7 JSON writes (pages, markdown preview, webhooks, menus, profile, locale), spider (116 URLs), active scan (all default rules, medium strength, ~10 min), passive rules |

How the signed-in scan worked: a session was opened with a normal login, and ZAP's replacer added its session cookie, `X-XSRF-TOKEN` and `Origin` to every request. The admin is an Inertia app whose links live in JSON props, so ZAP's spider found almost nothing by itself (a first `zap-full-scan.py` run reached a handful of URLs, then ZAP crashed in the browser-based DOM XSS rule). The seeded plan replaced it.

Left out of the active scan so it couldn't lock itself out or break the account: logout, password confirmation and change, two-factor, passkeys, account deletion, impersonation, backups and the scanning user's own record. The public site got the baseline scan only.

Raw reports aren't committed, because they hold session cookies and CSRF tokens.

### Alerts and verdicts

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

### Fixed

- **Cross-Origin-Resource-Policy** (`src/http/middleware/mod.rs`, `security_headers`): pages and JSON send `same-origin`, so other sites can't pull them in as `no-cors` resources (Spectre-style cross-origin reads). Built assets, uploads, `/img/…` and `/og/…` send `cross-origin`.

### Notes for the next scan

- Seed the admin's routes (e.g. from `laravel route:list`) instead of relying on ZAP's spider, which can't follow Inertia's JSON links. (Done in the 2026-12-15 scan.)
- Turn off rule 40026 (DOM XSS) with `strength: "Off"` (capitalised; `off` is rejected), or give the container more memory, because the browser it launches killed one run.

## Dependency audits

CI's **Dependency audit** job runs on pull requests that change `Cargo.lock`, `package-lock.json` or `deny.toml` (`.github/workflows/pr.yml`), and in the full CI (`.github/workflows/ci.yml`, started by hand, and `npm run ci -- audit`):

- **Rust:** `cargo deny check advisories` against the RustSec database, through the pinned `EmbarkStudios/cargo-deny-action`. RustSec advisories carry no reliable severity, so any vulnerability that isn't ignored fails the job, whatever its severity. A crate going unmaintained fails only for direct dependencies.
- **npm:** `npm run audit` (`scripts/audit-npm.mjs`) runs `npm audit` and fails on any high or critical advisory.

The same audit also runs every Monday on `main` (`.github/workflows/audit.yml`), so an advisory published against a dependency we already have fails a run, and GitHub emails the repository's admins, even when no pull request touches the dependencies and Dependabot is quiet.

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
