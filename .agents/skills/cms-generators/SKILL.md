---
name: cms-generators
description: The `npm run make:*` generators that scaffold working, tested code in this CMS — modules (add-ons), public and admin pages, admin CRUD resources, models and migrations. Use before writing any of those by hand, and whenever asked to add a module, page, screen, resource, model, table or migration.
---

# Generators

Start new code from a generator, then shape it. Every generator writes code that compiles, passes `cargo clippy`, `npm run check`, `types:check` and `translations:check`, and comes with a passing test. Each one:

- prints one line per file: `created  <path>`, `updated  <path>  (note)`, then numbered next steps;
- refuses to overwrite an existing file, and changes nothing when it refuses;
- takes `--dry-run`, which prints the same lines as `would create` / `would update` / `would run` and writes nothing.

Run `npm run make` for the list. Run generators from the repository root. Pass arguments after `--`.

## Which one

| Asked for | Run |
| --- | --- |
| An add-on, optional feature, anything that should switch on and off, compiled into the site | `npm run make:module -- <name>` |
| A plugin admins upload in Admin → System → Plugins, sandboxed, without a rebuild | `npm run make:plugin -- <id>` |
| A public page at `/x` | `npm run make:page -- x` |
| A staff page at `/admin/x` (dashboard, report, tool) | `npm run make:page -- admin/x` |
| A content type staff create, edit and delete | `npm run make:resource -- <plural> field:type …` |
| A table and model without admin screens | `npm run make:model -- <plural> field:type …` |
| A column, index or table change | `npm run make:migration -- add_<what>_to_<table>` |
| A content type, model or table that belongs to a module | the same command with `--module=<name>` |

Field types: `string` (up to 255 characters), `text`, `bool`, `int`; a trailing `?` makes one optional (not `bool`). The first field is the label shown in lists. Names: lowercase, `_` between words; resource and model names are the plural table name (`blog_posts` → `BlogPost`).

## make:plugin

```
npm run make:plugin -- shop-notes [--no-code] [--dir=../shop-notes] [--name="Shop notes"] [--description="…"]
```

Creates `plugins/shop-notes/` (or `--dir`), its own project (docs/features/plugins.md): `plugin.json` with a `greeting` setting and a `shop-notes` block, a README on building, packing and signing, and, unless `--no-code`, a Rust crate on the `cms-plugin` SDK (by path inside this checkout, else from the CMS version's git tag) whose code renders the block, draws an admin screen that keeps notes in records, and runs daily. `--no-code` writes a block template instead. Build with `cargo build --release --target wasm32-unknown-unknown` in its folder, then `cargo run -- plugins:pack plugins/shop-notes --code plugins/shop-notes/target/wasm32-unknown-unknown/release/shop_notes.wasm`. Choose a module when it needs the CMS's own models, tables or Vue pages; a plugin when admins should install it at runtime.

## make:module

```
npm run make:module -- reviews [--site] [--admin] [--block] [--description="Customer reviews."] [--no-add]
```

Neither `--site` nor `--admin` means both. Creates `modules/reviews/` (see docs/modules.md):

- `module.json` with a `REVIEWS_ENABLED` setting (on by default) and the CMS version range;
- `src/lib.rs`: the `Module` with `ReviewsConfig`, the routes, an admin prop for the sidebar entry, the permission `reviews.manage` (`MANAGE`, admin half only) and a `heading` setting (`SETTINGS`);
- `src/site.rs` → `/reviews`, page `reviews/Index`; `src/admin.rs` → `/admin/reviews`, page `admin/reviews/Index`, behind the core's admin guards plus `reviews.manage`; both show the heading setting;
- with `--block`, a ```` ```reviews ```` page block (`BLOCKS`, `blocks()`): `title` and `text` lines rendered into `<div class="reviews-block">`, and a test that it renders escaped (for a form in the admin's visual editor rather than plain text, also return a `BlockType` from `block_types()`; see `docs/features/markdown-and-blocks.md`);
- the Vue pages, `resources/js/admin/nav.ts` (shown to holders of `reviews.manage`), `lang/<locale>/` (including `server.json` for the permission and setting labels) and `tests/mod.rs` (renders, needs the permission, switched off, heading changed in settings).

Grant `reviews.manage` to roles in Admin → Roles; admins hold it already. Add settings to `SETTINGS` (`text`, `long_text`, `toggle`, `number`, `choice`; docs/modules.md has the API) and more permissions to `permissions()`; the admin forms follow. The scaffold also carries a commented `checks` stub: uncomment it to report configuration problems (`Check::warning`, `Check::error`) at startup, in `doctor` and on Admin → System; an error fails `doctor`. Page fields work the same way: return a `&[Setting]` from `page_fields()` and the page form gets a section for them. Blocks and page fields are documented in docs/modules.md.

Then installs it with `module:add` (cms.modules.json, tsconfig, `.env.example`, generated types and routes), unless `--no-add`. Run its tests with `cargo test --test modules reviews`.

Grow it in place: more handlers as files in `modules/reviews/src/`, routes in `routes()`, pages in `modules/reviews/resources/js/<bundle>/pages/`. Route names drop `app::modules::`, so `reviews::admin::index` is `route('reviews.admin.index')`.

## --module for make:resource, make:model and make:migration

With `--module=reviews`, everything goes into `modules/reviews/` instead of the core:

| Piece | Where |
| --- | --- |
| Migration | `database/migrations/`, and the table is added to `module.json` `"tables"` |
| Model and factory | `src/models/<singular>.rs`, as `app::modules::reviews::models::<Model>` (`pub mod models;` is added to `lib.rs`) |
| Admin handlers (`make:resource`) | `src/admin/<table>.rs`, routed at `/admin/reviews/<table>` inside the module's admin group, named `reviews.admin.<table>.*` |
| Pages | `resources/js/admin/pages/admin/reviews/<table>/` |
| Translations | `lang/<locale>/admin.json`, only strings the core doesn't already have |
| Tests | `tests/<table>.rs`, declared in `tests/mod.rs`; `cargo test --test modules <table>` |

`make:resource --module` needs the module's admin group to have the route marker comment that `make:module` writes (`// … adds admin routes above this line.`); a site-only module, or one written by hand, gets a message saying so and nothing changes. Model names share one TypeScript folder, so a name the core or another module already uses is refused.

## Migrations

`make:migration` writes `create_<table>_table` (id, a `name` column, timestamps) or `add_<x>_to_<table>` (an `alter` to fill in) templates, and an empty one for other names. Migration names are global across the core and modules, and the generator refuses a duplicate. Stamps always sort after the newest existing migration.

A module's `database/migrations/` runs with the core's (build.rs registers it). List its tables in `module.json` `"tables"`, so `module:remove` names them. Migrations only go forward: write a new one instead of editing one that may have run.

Then `cargo run -- migrate`. Tests migrate a fresh database themselves.

## After generating

1. Follow the printed next steps.
2. Translate the English placeholders the generator added to `resources/lang/<locale>/*.json` or the module's `lang/`.
3. Pages from `make:page` need `npm run routes:generate` before the frontend uses `route()` names.
4. Extend the generated test with the feature's real rules, then check with `cms-verify`.

The generators lay out the files; `cms-conventions`, `cms-admin-feature` and `cms-site-page` say how to fill them.
