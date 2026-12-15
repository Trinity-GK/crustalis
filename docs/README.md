# Crustalis documentation

Crustalis is a CMS built on Laravel for Rust (Axum) with Inertia v3 and Vue 3, shipped as one image that runs as two services: the public **site** (Tailwind and a [UI kit](features/ui-kits.md), shadcn-vue by default) and the **admin** panel (Nuxt UI).

| Guide | What's in it |
| --- | --- |
| [Feature guide](features/README.md) | Every feature, one page each: what it's for, how to use it in the admin, its settings and code examples |
| [Getting started](getting-started.md) | Install, run locally, first admin, demo data, common errors |
| [Architecture](architecture.md) | Two services from one image, project layout, how a request flows |
| [Content](content.md) | Pages, revisions, approvals, translations, trash, Markdown, media, page cache |
| [Content types](content-types.md) | Posts and other types besides pages: the design, and adding a type |
| [Users and security](users-and-security.md) | Sign-in, 2FA, roles and permissions, sudo mode, audit log, API tokens, headers |
| [AI assistants](ai-assistants.md) | Connecting AI assistants (MCP clients), the tools they get, OAuth and tokens |
| [Frontend](frontend.md) | The two bundles, layouts, typed props and routes, forms, Nuxt-style helpers |
| [Languages](languages.md) | Interface translations, server messages, translated pages |
| [Realtime](realtime.md) | WebSockets with Reverb and Echo, live props, presence, whispers |
| [Notifications](notifications.md) | Notices in the admin and by email, each person's choices, and sending them from a module |
| [Configuration](configuration.md) | Every environment setting |
| [Deployment](deployment.md) | Docker, platforms, scaling, Redis, PgBouncer, CDN, scheduler, backups, health |
| [Operations](operations.md) | Off-site encrypted backups, uptime monitors, heartbeat, error reporting: what to set up on your side |
| [The module API](module-api.md) | What modules may rely on through 1.x, and a guide to writing one |
| [Versions and upgrading](upgrading.md) | Semantic versioning, the CHANGELOG, upgrading safely, making a release |
| [Testing](testing.md) | Test layout, fakes, checks CI runs |
| [Importing](importing.md) | Bringing pages and posts over from WordPress or Markdown files |
| [Modules](modules.md) | Optional features in `modules/`: adding, removing and writing one |
| [Your own admin](custom-admin.md) | Replacing the built-in admin with your own screens while keeping every module |
| [Examples](examples.md) | The example pages (a module) and what each one teaches |
| [Business rules](business-rules.md) | Every rule the app enforces, each with the test that proves it |
| [Roadmap](roadmap.md) | What the next versions bring, 1.1 to 2.0 |
| [Plugins (design)](plugins.md) | Plugins admins install at runtime: declarative ones and sandboxed WebAssembly ones ([guide](features/plugins.md)), and how they're kept safe |
| [Multi-site (design)](multi-site.md) | Several sites on one installation: the design, and what is built |
| [The module plan](module-plan.md) | The design behind the module system that took the CMS to 1.0 |
| [Feature parity](parity.md) | What this base offers compared with Nuxt and Loco.rs, and what's missing |
| [Security scan](security-scan.md) | The latest OWASP ZAP scan: what was scanned, what it found and what was done |

AI coding assistants: `AGENTS.md` (read by coding agents) points to skills in `.agents/skills/`. The `cms-*` skills teach this app's conventions and recipes; the others cover the framework.

Framework docs for the installed version live in `~/.cargo/registry/src/*/laravel-rust-<version>/docs`, where `<version>` is the one `Cargo.lock` names for `laravel-rust`.
