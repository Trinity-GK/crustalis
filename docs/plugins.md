# Plugins installed at runtime (design)

Status: phase 1, declarative plugins, is built in the `plugins` module ([guide](features/plugins.md)). Phase 2, WebAssembly plugins, is built: the interface, the runtime, blocks, checks, routes, AI tools, schedules, records, reading and writing content, HTTP, admin screens and overview cards as JSON, page events, page sections and fields, and a template (`npm run make:plugin`) ([guide](features/plugins.md#plugins-with-code)). `cms:plugin@1.1.0` (1.8) adds events about people (as person tokens), template email through the email module, and calls put off until later (`defer`). Editor panels and a plugin registry are not built yet. [Modules](modules.md) stay the way to extend the CMS with compiled Rust and Vue; this page designs a second, sandboxed tier that admins install from Admin → System → Plugins without a rebuild, the way WordPress plugins are installed.

## Why not WordPress's way

A WordPress plugin is PHP running inside WordPress with full access: one bad or hostile plugin owns the site. This CMS is one compiled Rust binary, so the equivalent (loading a native library at runtime) is worse: Rust has no stable ABI, so a library built with another compiler version can crash the server, and nothing limits what it does. Editors such as Zed rejected native libraries for the same reasons.

What other systems do instead, and what we take from each:

| System | How plugins run | What we take |
| --- | --- | --- |
| EmDash (Cloudflare, 2026) | Each plugin in its own isolate; a manifest lists what it may touch; the admin approves it; admin UI as JSON ("Block Kit"); signed registry | The whole shape: sandbox, capabilities, JSON UI, signatures |
| Zed | WebAssembly components with versioned WIT interfaces; CI builds every extension | Versioned interfaces, so old plugins keep working |
| Shopify Functions | WebAssembly with no network and hard instruction limits | Hot-path hooks (blocks, checks) are pure functions with budgets |
| Directus | Sandboxed API hooks with declared scopes; Vue app extensions are trusted | Plugin JavaScript in the admin is a separate, trusted tier |
| Figma | Logic in a sandbox, UI in an iframe | Keep logic and UI apart |
| Strapi, Payload | npm packages and an admin rebuild | That's what modules already are |

## The design

**A plugin is a signed package with a manifest, optionally a WebAssembly component, and UI described as data.** A `plugins` module (compiled in like any other) is the bridge: it loads packages, runs them in Wasmtime and plugs them into the same hooks modules use.

```
plugin.json        id, name, version, cms: ">=1.6, <2", code,
                   capabilities, settings, permissions, page_fields, blocks, nav, csp,
                   routes, schedules, tools
plugin.wasm        optional; without it the plugin is declarative only
ui/*.json          admin screens, dashboard cards and editor panels as JSON UI
assets/            CSS and images
lang/<locale>/*.json
```

### 1. Declarative plugins first

Most of what people install WordPress plugins for is data: a setting, a permission, a page field, a sidebar link, a block that's a template. These need no code at all, so nothing can go wrong at runtime. The manifest declares them with the same kinds modules use (`Setting`, permissions, page fields, CSP origins), and blocks are logic-less templates whose output goes through the same sanitizer as page bodies. The WebAssembly tier is a superset of this, so it comes first.

### 2. Code as WebAssembly components

Plugin code is a WebAssembly component (Rust first, with TinyGo, C and, later, JavaScript through componentize-js) that implements a versioned WIT world, `cms:plugin@1.0.0`. It runs in Wasmtime with:

- **no ambient access:** no files, network, database or environment. Everything goes through host functions the admin approved at install (below);
- **budgets:** an epoch deadline per call (about 50 ms to render a block or run a check, 5 s for a request, 60 s for a queued event) and a memory cap (about 64 MB);
- **isolated failure:** a failing block renders empty and logs; it never turns a page into a 500.

What a plugin can export, mapped to the module hooks:

| Plugin export | Module hook it feeds |
| --- | --- |
| `render-block(kind, source)` → HTML (sanitized by the host) | `blocks` |
| `content-checks(draft)` → problems | `content_checks` |
| `page-section(page)` → HTML (sanitized) | `page_section` |
| `on-event(event)`, queued on the worker | events and listeners |
| `on-schedule(name)`, under the scheduler lock | schedules |
| `handle-request(request)` → response | routes, only under `/plugins/{id}/…`, `/admin/plugins/{id}/…` and `/api/plugins/{id}/…` |
| `dashboard-card`, `editor-panel` → JSON UI | `dashboard`, `editor_panel` |
| `call-tool(name, args)` | MCP `tools` |

What the host offers, each behind a capability the admin approves: read content, write content (through the same editing path as the admin, so revisions, approvals, locks and the audit log apply, recorded as "via plugin X"), publish, read media, read its settings, its own key-value store and records, outbound HTTP to declared hosts only (through the SSRF guard), send template email through the email module, send notices, translate, log.

Plugins get no SQL and no migrations. They store data as records: JSON rows per plugin, collection, site and, optionally, user. Because the bridge owns that table, it answers the data export (`personal_data`) and account deletion (`forget`) for every plugin without trusting plugin code.

### 3. UI without rebuilding Vite

- **Admin:** plugins describe screens, cards and panels as JSON (forms, tables, buttons that call the plugin's admin routes). A host `PluginScreen.vue` draws them with the admin's own components. No plugin JavaScript runs in the admin, so the admin's session and CSRF token stay out of reach, and the CSP stays as it is.
- **Site:** plugins return HTML from WebAssembly. The Rust server sanitizes it with the same allowlist as page bodies, so it renders on the server, works with SSR and the page cache, and needs no change to the strict CSP. The Node SSR process never runs plugin code.
- **Later, "trusted UI":** interactive widgets as prebuilt, content-hashed ES modules served from the site's own origin and pinned with import-map `integrity`. The admin must approve this separately, marked in red, because that code runs with the visitor's or editor's session.

### 4. Installing, signing and many servers

- **Install:** Admin → System → Plugins → upload a `.cmsplugin` file or pick one from a signed index. The admin sees what it asks for (capabilities, hosts, public routes) and approves. An update that asks for more asks again.
- **Signing:** every file's SHA-256 is in a signed manifest (Sigstore or minisign). Unsigned packages are refused unless `PLUGINS_ALLOW_UNSIGNED=true` for local development. A signature proves who published it, not that it's safe: the capability review is the real control.
- **Many servers:** the package goes to the private bucket, and a `plugins` row records its hash, signature, approved capabilities and per-site state. A version key in the shared cache tells every site, admin and worker process to download, verify, compile (cached on disk by hash) and swap its plugin list. A kill switch disables a plugin everywhere at once.
- **Versions:** the host keeps implementing older WIT worlds (`@1.0.0`, `@1.1.0`, …), so a plugin built for 1.0 keeps working. Breaking changes wait for CMS 2.0, as for modules.

### What the kernel needs

All additive, each with a do-nothing default, so modules are unaffected:

- blocks, settings, permissions, page fields and tools that can be added after startup (today they're `&'static` slices and a bare `fn` for block rendering);
- catch-all routes for `/plugins/{id}/…` and `/admin/plugins/{id}/…` (routes are built once at startup);
- the page cache key includes the plugins version, so turning a plugin on or off refreshes pages.

### Kept out on purpose

Raw SQL and migrations, `<head>` tags, taking over the home page, arbitrary top-level routes, request middleware, and plugin JavaScript in the admin by default. Each would let one plugin break or read every page.

### Rejected

- **Native libraries (`dlopen`):** no stable ABI, no isolation.
- **Embedded Lua, Rhai or QuickJS in the server process:** one language each, and a bug in the engine is a bug in the server. Rhai stays a good fit for small expressions (form logic, computed fields).
- **V8 (deno_core):** heavy, and a large attack surface inside the server.
- **Module Federation for admin UI:** plugin code would run with full admin privileges.
- **Out-of-process apps only:** too slow for blocks and checks. They come later as "remote plugins": the same manifest with an `endpoint` instead of `plugin.wasm`, for events and routes only. The webhooks module already covers the outgoing half.

## Phases

1. **1.6, declarative plugins:** *done*, except page fields, which moved to 1.7 and are done there. The manifest, Admin → System → Plugins (upload, review, switch on per site, settings, remove), settings, permissions, template blocks, sidebar links, translations, CSP origins, ed25519-signed packages, `plugins:keygen` and `plugins:pack`, and every process reloading within seconds. Packages are stored in the database rather than the bucket, and the kernel gained hooks that answer while running (`permissions_now`, `block_now`, `translations_now`, `translate_now`) instead of the dynamic registries sketched above.
2. **1.7, WebAssembly plugins:** `cms:plugin@1.0.0`, the Rust SDK and a template repository, the exports and host functions above, JSON UI, records with automatic data export and deletion. *Built so far:* the interface, the SDK and an example, `render-block`, `content-checks`, `handle-request` (under `/plugins/{id}/` only), `call-tool`, `on-schedule`, `admin-screen`, `dashboard-card`, `on-event`, `page-section`, page fields, and the host's log, site, time, settings, records (site-wide, and about a person with automatic data export and deletion), content reads and HTTP. Code is stored in the database next to the package rather than a bucket, compiled once per package, and run in a fresh instance per call with fuel (not epochs) as the budget, so blocks rendered inside synchronous Markdown can be run to completion without a runtime.
3. **1.8, `cms:plugin@1.1.0`:** *done.* Events about people (`form.submitted`, `contact.received`, `comment.created`, `newsletter.confirmed` and others) with person tokens instead of addresses, template email through the email module (`mail`, `mail-anyone`) within per-site limits, and `defer` for calls up to 30 days later. Plugins built for 1.0.0 keep working.
4. **Later:** remote plugins, JavaScript authoring, trusted UI, content types from plugins (after content modelling), a hosted registry that builds plugins from source.
