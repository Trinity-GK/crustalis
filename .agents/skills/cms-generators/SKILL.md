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
| An add-on, plugin, optional feature, anything that should switch on and off | `npm run make:module -- <name>` |
| A public page at `/x` | `npm run make:page -- x` |
| A staff page at `/admin/x` (dashboard, report, tool) | `npm run make:page -- admin/x` |
| A content type staff create, edit and delete | `npm run make:resource -- <plural> field:type …` |
| A table and model without admin screens | `npm run make:model -- <plural> field:type …` |
| A column, index or table change | `npm run make:migration -- add_<what>_to_<table>` |
| A table owned by a module | `npm run make:migration -- create_<table>_table --module=<name>` |

Field types: `string` (up to 255 characters), `text`, `bool`, `int`; a trailing `?` makes one optional (not `bool`). The first field is the label shown in lists. Names: lowercase, `_` between words; resource and model names are the plural table name (`blog_posts` → `BlogPost`).

## make:module

```
npm run make:module -- reviews [--site] [--admin] [--description="Customer reviews."] [--no-add]
```

Neither `--site` nor `--admin` means both. Creates `modules/reviews/` (see docs/modules.md):

- `module.json` with a `REVIEWS_ENABLED` setting (on by default) and the CMS version range;
- `src/lib.rs`: the `Module` with `ReviewsConfig`, the routes, and an admin prop for the sidebar entry;
- `src/site.rs` → `/reviews`, page `reviews/Index`; `src/admin.rs` → `/admin/reviews`, page `admin/reviews/Index`, behind the core's admin guards;
- the Vue pages, `resources/js/admin/nav.ts`, `lang/<locale>/` and `tests/mod.rs` (renders, staff only, switched off).

Then installs it with `module:add` (cms.modules.json, tsconfig, `.env.example`, generated types and routes), unless `--no-add`. Run its tests with `cargo test --test modules reviews`.

Grow it in place: more handlers as files in `modules/reviews/src/`, routes in `routes()`, pages in `modules/reviews/resources/js/<bundle>/pages/`, models in the module's `src/` with `crate::` paths. Route names drop `app::modules::`, so `reviews::admin::index` is `route('reviews.admin.index')`.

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
