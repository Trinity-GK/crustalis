# Plan: admin showcase mode

Status: phase 1 (the live showcase server) built, see [docs/features/showcase.md](../features/showcase.md); built with a temporary SQLite file instead of an in-memory database, because each pooled connection would get its own empty in-memory one. Phase 2 (the static export) not started.

## Goal

Let anyone try the admin without an account on a real site:

- A visitor signs in with a published demo login and browses every admin screen.
- They can open forms, menus and filters, but nothing they do is saved.
- Everything they see is fake data made locally. No real database or customer data is involved.
- In the end it can run as a static site (GitHub Pages, the website repo, any CDN), with no CMS server and no database.

## The approach in one paragraph

`SHOWCASE_MODE=true` makes the CMS binary run on a throwaway in-memory SQLite database. It fills that database with fake data from a new `showcase` seeder, and refuses every request that would change something. That mode is useful on its own, as a live demo server. It's also the generator for the static version: a script signs in to a local showcase server, visits every admin screen in both languages, and saves what the server sends. A small adapter in the admin's JavaScript then answers navigation from those saved files instead of a server. So the fake data and the "browse only" rules are built once, in Rust, and the static site is a recording of them.

Why not write the static site by hand, or fake the data in JavaScript? There are 75 admin pages across the kernel and modules, and their props come from Rust handlers. Hand-made fake props would drift from the real ones on every change. A recording made by the real handlers can't drift: CI can re-record it on every release.

## Phase 1: `SHOWCASE_MODE` on the server

### Configuration

- Add a `SHOWCASE_MODE` env var, default `false`, to the `cms` config next to `ADMIN_URL`.
- When it's on, the app starts with these fixed values, whatever the environment says:
  - **Database:** `DB_CONNECTION=sqlite` and `DATABASE_URL=sqlite::memory:`, with one shared connection so the in-memory database lives as long as the process. `DATABASE_URL` from the environment is ignored, so a showcase can never touch a real database by mistake.
  - **Other services:** `QUEUE_CONNECTION=sync`, `MAIL_MAILER=log`, `CACHE_STORE=array`, `SESSION_DRIVER=cookie`, `BROADCAST_CONNECTION=log`, and media on a temporary local disk.
  - **Sign-ins:** `REGISTRATION_ENABLED=false` and `REQUIRE_STAFF_2FA=false`.
- On boot it runs the migrations and the `showcase` seeder, then logs one line: "Showcase mode: in-memory demo data, changes are refused."
- `doctor` and Admin → System report showcase mode as a warning, so it's never mistaken for a real install.
- The demo seeder refuses to run in production today. The showcase seeder may run anywhere, because it only ever writes to the in-memory database. A startup check enforces that, and a test proves it.

### Browse only

A middleware on both the admin and site roles refuses every `POST`, `PUT`, `PATCH` and `DELETE` with a `403` and the message "This is a showcase: changes are turned off." Inertia shows it as a toast, and the page stays where it was. It allows only:

- **Session:** `POST /login` and `POST /logout`.
- **Requests that only check or show something:** requests with the `Precognition` header (19 routes use live validation), and `POST /markdown-previews`, which renders the editor preview.
- **Page locks:** `POST /pages/{page}/lock` and `DELETE /pages/{page}/lock`. They're answered with a fake "you hold the lock" instead of writing, so the editor opens normally.

Everything else is refused, including AI tool calls, plugin admin-screen posts and API writes. A test walks the route list and checks that every write route is refused, so a route added later is covered without anyone remembering to.

The parts that leave the server are switched off: outbound mail and webhooks, plugin HTTP requests, backups, the scheduler, the MCP endpoint and API tokens (their screens still show, with fake tokens). Plugins' WebAssembly still runs, so the countdown example and its screens work.

### What the admin shows

- A shared prop, `showcase: true`.
- A thin banner at the top of every admin page: "Showcase: browse freely. Changes aren't saved." with a link to the project.
- The sign-in page shows the demo accounts (admin, editor and writer) with their shared password and a button to fill each in, so roles can be compared.
- Save, delete and publish buttons stay visible and clickable, because seeing them is the point of the showcase. Clicking one shows the toast.
- Screens that only make sense with real secrets say so: two-factor setup, passkeys, API tokens and AI assistant tokens.

### Fake data: the `showcase` seeder

It builds on `database/seeders/demo.rs`, but aims to make every screen look used:

- **Accounts:** the demo admin, editor, writer and customer, plus about 20 more people, some suspended and some with 2FA. Roles include a custom one.
- **Content:** about 30 pages and posts in English and Japanese, with tags, menus, content types and globals. Revisions, scheduled posts, drafts, and changes waiting for approval.
- **Media:** about 20 images in folders, with focal points. They're generated at seed time (gradients with a title, reusing the share-card renderer), so no binary files go in the repo.
- **Module data:** comments (approved, pending and spam), contact messages, newsletter subscribers, analytics visits spread over 90 days, redirects and audit log entries.
- **Plugins:** the countdown example installed and switched on, with a few dates.
- **Repeatable output:** everything uses a fixed random seed. Dates are relative to the moment the seeder runs, so "3 days ago" always reads right.

**Done when:** `SHOWCASE_MODE=true crustalis` starts with no database configured. A visitor can sign in as the demo admin and open every admin screen with data on it. Every write is refused with the toast, and nothing outside the process is touched. Tests cover the forced settings, the write guard over every route, and the seeder.

## Phase 2: the static admin

### Recording

`npm run showcase:export` does the following:

- **Builds:** the admin assets with `VITE_SHOWCASE=static`.
- **Starts:** a showcase server on a free port (never 8000, 8001, 8080, 5173 or 13714).
- **Records:** for each demo account, it signs in and visits every admin `GET` route with the Inertia headers, saving the Inertia page JSON to `dist/showcase/<account>/<path>.json`.
  - The route list comes from `route:list`, with ids filled in from the seeded data: every page, user, media item and plugin, both locales.
  - Common query strings are recorded too: the first two pages of every list, each status filter, and a few searches.
  - So are the JSON endpoints the admin calls while browsing, such as `/page-search`, `/media-library` and image variants.
- **Copies:** the built assets and the images.

The result is a folder of HTML, JS, CSS, images and JSON, usually a few MB.

### The adapter

With `VITE_SHOWCASE=static`, the admin's `app.ts` installs a small layer between Inertia and the network:

- **Navigation:** visiting a URL loads the recorded JSON for the signed-in demo account. A page that wasn't recorded shows a "This screen isn't part of the showcase" page instead of breaking.
- **Signing in:** happens in the browser. It checks the demo email and password against the published list, keeps the chosen account in `sessionStorage`, and starts using that account's recordings. There's no real authentication, because nothing is protected: everything in the bundle is public fake data.
- **Writes:** every `POST`, `PUT`, `PATCH` and `DELETE` gets the same toast as on the server.
- **Previews and filters:** the editor preview uses a recorded preview of the page's current body. Search and filters fall back to the nearest recorded result.
- **Live updates:** realtime (Echo) is off.

The recording is built from the server's real output, so props, translations and the share-card images match what a real install shows.

### Hosting

- The folder works under any base path. The website repo (`michael-trinity/laravel-rust-cms-website`) can serve it at `/showcase/admin/` and drop its placeholder screenshots, since live pages replace them.
- A workflow re-records the showcase for each release tag, so it always matches the latest version.

**Done when:** `npm run showcase:export` produces a folder that, served by any static file server with no CMS process and no database:
- lets a visitor sign in as each demo account;
- opens every recorded admin screen in English and Japanese;
- shows the toast for every save;
- shows the "not part of the showcase" page for anything not recorded.

A Playwright run against the folder checks a sample of screens and a refused save.

## Phase 3 (optional): the public site in the showcase

The same recording can cover the public site (pages, blog, search), so "view on site" links from the admin work. The site is mostly server-rendered HTML already, so this is a plain crawl. It's left to last because the website already shows the public side.

## Risks

- **Coverage of the static version:** screens behind a query string or a click that loads data (search, filters, the media picker) only show what was recorded. The fallback page keeps this honest. The export prints a list of routes it couldn't record, and CI fails if a kernel admin page is missing.
- **Size:** recording every page in two languages for three accounts can grow quickly. Recording other accounts only for screens that differ by permission, and gzip on the host, should keep it under 20 MB.
- **A showcase mistaken for a real site:** the banner, the doctor warning, and the forced in-memory database together make that hard. The binary refuses `SHOWCASE_MODE` when `APP_ROLE` is `worker` or `scheduler`.
- **Drift:** a new admin page without seeded data shows up empty. The seeder lives next to the demo seeder, and the "every screen has data" check in phase 1 catches it.

## Open questions

1. **Live or static first:** should the first release ship only the static export, or also a hosted live showcase server (for example on Railway), which covers search and filters fully?
2. **Which accounts:** should visitors choose between admin, editor and writer, or only see the admin?
3. **Where it lives:** should the static showcase be served from the website repo at `/showcase/admin/`, or from GitHub Pages on `Trinity-GK/crustalis`?
4. **Clicking save:** should a refused save only show the toast, or pretend to save within the tab (so a visitor sees their edit until they reload)? Pretending feels nicer but needs far more client code.
5. **Modules:** should every module be on in the showcase, including optional ones like analytics, newsletter and API, or only the default preset?
