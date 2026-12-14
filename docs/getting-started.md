# Getting started

## Requirements

- Rust 1.99 or newer (edition 2024), with the `wasm32-unknown-unknown` target for the plugin tests (`rustup target add wasm32-unknown-unknown`)
- Node 22.18+ or 24.11+
- For Postgres backups: `pg_dump` matching your server's major version (the Docker image includes it)

## A new site from the CMS

Each site is its own repository, cloned from this one, and takes in CMS updates from here:

```sh
npx github:Trinity-GK/create-cms my-site
```

[create-cms](https://github.com/Trinity-GK/create-cms) asks for the site's GitHub repository and a preset, then lists every module with the preset's ticked: space ticks or unticks, Enter confirms. Or pass it all: `--preset blog --modules forms,mcp --repo your-org/my-site` (`--no-github` to skip the repository). It clones the CMS, keeps it as the `upstream` remote (fetch only, so a site's changes never go back by mistake), makes the site's private repository, and runs `npm install` and `npm run setup`. Then `cargo run -- user:create-admin` and `npm run dev`.

By hand, that is:

```sh
git clone https://github.com/Trinity-GK/crustalis.git my-site
cd my-site
git remote rename origin upstream
git remote set-url --push upstream DISABLED
gh repo create your-org/my-site --private --source . --push
npm install
npm run setup                                  # pick a preset: minimal, blog, site, headless or everything
```

`npm run setup` makes the `.env` with a new `APP_KEY`, installs the preset's modules and runs the migrations. Set `APP_NAME` in `.env`. Put the site's own code in its own modules (`npm run make:module`) and in `resources/`, and leave the kernel alone: then updates merge cleanly.

To take in a CMS update, back up the database, then:

```sh
npm run cms:update               # the newest release; --to v1.2.0 for another, --to main for unreleased work
npm run ci                       # format, lint, tests, audit and browser tests
```

`cms:update` fetches `upstream`, shows the [CHANGELOG](../CHANGELOG.md) since your version with its upgrade notes and asks before merging. Then it installs packages, installs anything a module now requires and the modules of features that left the kernel since your version ([upgrading to 2.0](upgrading.md#upgrading-a-1x-site-to-20)), and runs the migrations. If the merge stops on conflicts, fix them and commit, then run `npm run cms:update -- --finish`.

`npm run dev` uses ports 8000 and 8001 in every copy, so run one site's dev servers at a time.

## First run in this repository

```sh
cp .env.example .env
cargo run -- key:generate          # writes APP_KEY
npm install
cargo run -- migrate
cargo run -- db:seed               # a sample "Welcome" page (the pages module's)
cargo run -- user:create-admin     # asks for name, email and password
npm run dev                        # site, admin, queue worker and Vite
```

| URL | What |
| --- | --- |
| http://127.0.0.1:8000 | Public site |
| http://localhost:8001/admin | Admin panel |
| http://127.0.0.1:8000/examples | Site example page (when `EXAMPLES_ENABLED=true`) |
| http://localhost:8001/admin/examples | Admin examples |

The two services use different hostnames on purpose: cookies are per host, so signing in to one doesn't sign you in to the other, as on two real domains.

Staff must set up two-factor authentication before the admin opens. For quick local testing set `REQUIRE_STAFF_2FA=false` and restart.

## Demo data

```sh
cargo run -- db:seed demo
```

Adds an admin, an editor, a writer (who needs approval to publish) and a customer, all with the password in [database/seeders/demo.rs](../database/seeders/demo.rs) and no 2FA, plus, from the pages module ([seeding.rs](../modules/pages/src/seeding.rs)), a translated page, a draft, a trashed page and a change waiting for approval. Each installed module adds its own demo content (`Module::demo`). It refuses to run in production.

## Live updates locally

Set in `.env`:

```ini
BROADCAST_CONNECTION=reverb
REVERB_APP_ID=local
REVERB_APP_KEY=local-key
REVERB_APP_SECRET=local-secret
```

then run `npm run dev:reverb` in a second terminal next to `npm run dev`.

## Everyday commands

| Command | What it does |
| --- | --- |
| `npm run dev` | Site (8000), admin (8001), queue worker, Vite; all restart on changes |
| `npm run dev:reverb` | WebSocket server on 8080 |
| `cargo test` | All tests |
| `npm run check` / `check:fix` | Lint and format the frontend |
| `npm run types:check` | Vue type check |
| `npm run types:generate` | TypeScript types from Rust structs |
| `npm run routes:generate` | Typed `route()` helper from the Rust router |
| `npm run translations:check` | Every UI string has a Japanese translation |
| `npm run make` | List the generators below (each takes `--dry-run`) |
| `npm run make:page -- pricing` | Scaffold handler, route, Vue page and test (`admin/reports` for a staff page) |
| `npm run make:resource -- projects title:string done:bool` | Admin CRUD: migration, model, handlers, pages, translations, tests |
| `npm run make:model -- projects title:string` | Migration, model and factory, no screens |
| `npm run make:migration -- add_rating_to_reviews` | A migration |
| `npm run make:module -- reviews` | A module with site and admin pages, an on/off setting and tests, installed |
| `npm run make:plugin -- shop-notes` | A plugin to upload in Admin → System → Plugins: a block, an admin screen and a daily run in Rust (`--no-code` for a template block only) |
| `… --module=reviews` | `make:resource`, `make:model` and `make:migration` inside a module instead of the core |
| `cargo run -- route:list` | All routes |
| `cargo run -- schedule:list` | Scheduled tasks and next runs |

## Common problems

| Symptom | Cause and fix |
| --- | --- |
| `failed to remove file ... crustalis.exe: Access is denied` (Windows) | A running server holds the exe. Use another build folder: `cargo run --target-dir target/test -- <command>` |
| `400 Bad Request` on `localhost:8001` | Another server (often the Docker stack) owns the port. Stop it: `docker compose --env-file docker/compose.env stop` |
| `/admin/examples` is 404 | `EXAMPLES_ENABLED=true` missing from `.env` |
| Browser: `WebSocket connection to ws://localhost:8080 failed` | Reverb isn't running: `npm run dev:reverb` |
| Page shows old JS after `npm run build` | With `APP_DEBUG=false` the server reads the Vite manifest at startup; restart it |
| A stale `public/hot` file | Delete it when no Vite dev server is running |
