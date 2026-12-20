# Laravel for Rust Application

This is a full-stack Laravel for Rust application with an Inertia + Vue 3 + TypeScript frontend: the public site in Tailwind and a UI kit, the admin in Nuxt UI.

## Project Layout

The repository is a Cargo workspace: the kernel (`crates/cms-kernel`, whose code is in `src/`), one crate per module (`modules/<name>`), and the site (`app/`), which is the kernel plus the modules in `cms.modules.json`. Tests and `#[laravel::test]` use the site's library, `app`, which re-exports the kernel. Features move out of the kernel into modules over time (see `docs/modules.md`).

- `app/` — The site crate: `main.rs`, and `lib.rs`, which installs the modules and re-exports the kernel as `app::…`.
- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `src/modules/` & `modules/` — The module system, and the modules: crates (`cms-module-<name>`) that use the kernel as `cms_kernel::…`, installed by `cms.modules.json` (see `docs/modules.md`).
- `database/migrations/` — SQL migrations.
- `resources/js/site/` & `modules/admin/resources/js/admin/` — The two Vue bundles: Inertia pages, layouts and components for the public site and the admin panel (the admin module's; `@/admin/…` resolves there). `resources/js/admin/` holds only the site's own staff pages. A module's own pages are in `modules/<name>/resources/js/`.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Answer anything a request can get wrong with an error (`?`, `abort`, `invalid!`), never a panic: `unwrap()` outside tests fails clippy, and an `expect("…")` is only for an invariant it names.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas. The `cms-*` skills describe this app and take precedence over the generic framework skills where they differ (for example, this app's frontend is Vue, not React):

- `cms-conventions` — Load first for any change: site/admin split, where code goes, generated types and routes, translations, known pitfalls.
- `cms-admin-feature` — Adding admin screens and CRUD: permissions, policies, routes, Nuxt UI pages, navigation, audit log, tests.
- `cms-site-page` — Public pages: SEO on the server, content cache, SSR-safe Vue, the site's UI kit.
- `cms-realtime` — Live updates: broadcast events, channel rules, live props, presence, whispers.
- `cms-verify` — The checklist before a change is done, and browser checks with demo data.
- `cms-generators` — The `npm run make:*` scaffolds (modules, pages, admin resources, models, migrations). Start new code from one instead of writing it by hand.

Framework skills:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
