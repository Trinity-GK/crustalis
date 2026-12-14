# Generators

The `npm run make:*` scripts write the first version of new code: a module, a page, an admin resource, a model or a migration. What they write compiles, passes the linters and the type and translation checks, and comes with a passing test. Start from one instead of writing those files by hand.

## Settings

The generators read no environment settings. Each one:

- prints one line per file (`created  <path>`, `updated  <path>`), then numbered next steps;
- refuses to overwrite a file that exists, and then changes nothing;
- takes `--dry-run`, which prints what it would write (`would create`, `would update`) and writes nothing.

Run them from the repository root, with arguments after `--`. `npm run make` lists them all with an example each.

| Command | Writes |
| --- | --- |
| `npm run make:page -- pricing` | A public page at `/pricing`: handler, route, Vue page and test |
| `npm run make:page -- admin/reports` | A staff page at `/admin/reports`, with the admin module installed; give it a sidebar entry in the site's own `resources/js/admin/nav.ts` |
| `npm run make:resource -- projects title:string done:bool` | Admin CRUD: migration, model and factory, handlers, routes, list and form pages, translations, tests |
| `npm run make:model -- projects title:string` | Migration, model and factory, and a test; no screens |
| `npm run make:migration -- add_rating_to_reviews` | One migration |
| `npm run make:module -- reviews` | A module in `modules/reviews/`, installed |

**Field types** for `make:resource` and `make:model`: `string` (up to 255 characters), `text`, `bool`, `int`. A trailing `?` makes a field optional (not `bool`). The first field is the label shown in lists. The name is the plural table name; the model is its singular (`blog_posts` becomes `BlogPost`).

**Migration names**: `create_<table>_table` starts a table (id, a `name` column, timestamps), `add_<what>_to_<table>` writes an `alter` to fill in, and any other name gets an empty migration. Names are unique across the core and every module, and the generator refuses a duplicate. The date stamp always sorts after the newest migration, so never number one by hand.

**`make:module` options**: `--site` or `--admin` for one half only (neither means both), `--block` for a page block, `--description="…"`, and `--no-add` to leave it uninstalled.

**`--module=<name>`** makes `make:resource`, `make:model` and `make:migration` write into that module instead of the core.

## For developers

A worked example: a "reviews" module with an admin screen to manage reviews.

```sh
npm run make:module -- reviews --description="Reader reviews under each page"
npm run make:resource -- reviews body:text rating:int page_id:int --module=reviews
cargo run -- migrate
cargo test --test modules reviews
```

The first command writes `modules/reviews/` and installs it:

- `module.json`, with a `REVIEWS_ENABLED` setting (on by default) and the CMS version range;
- `src/lib.rs`, the `Module` with its config section, routes, the permission `reviews.manage` and a `heading` setting;
- `src/site.rs` (`/reviews`) and `src/admin.rs` (`/admin/reviews`, behind the admin guards and `reviews.manage`);
- the Vue pages, a sidebar entry in `resources/js/admin/nav.ts`, `lang/<locale>/` and `tests/mod.rs`.

The second adds, inside the module:

| Piece | Where |
| --- | --- |
| Migration | `modules/reviews/database/migrations/`, and `reviews` is added to `module.json` `"tables"` |
| Model and factory | `modules/reviews/src/models/review.rs`, as `app::modules::reviews::models::Review` |
| Handlers | `modules/reviews/src/admin/reviews.rs`, routed at `/admin/reviews/reviews`, named `reviews.admin.reviews.*` |
| Pages | `modules/reviews/resources/js/admin/pages/admin/reviews/reviews/` |
| Tests | `modules/reviews/tests/reviews.rs` |

Then grant `reviews.manage` to a role under **Admin → Roles** (admins hold it already) and translate the English placeholders the generator added.

A page in the core:

```sh
npm run make:page -- pricing --dry-run   # see what it would write
npm run make:page -- pricing             # src/http/handlers/pricing.rs, resources/js/site/pages/Pricing.vue, tests/pricing_page.rs
npm run routes:generate                  # before Vue uses route('…') for it
```

A migration for a module's table:

```sh
npm run make:migration -- add_reply_to_reviews --module=reviews
cargo run -- migrate
```

## Limits and gotchas

- `make:page` and `make:resource --module` add routes at marker comments (in `src/routes/web.rs` for pages, and the one `make:module` writes in a module's admin group). A module written by hand, or a site-only module, has no marker: the generator says so and changes nothing.
- `make:resource` in the core doesn't add a sidebar entry: add one in the site's own `resources/js/admin/nav.ts` (a `ModuleNav`, like a module's) if the screen should have one.
- Model names share one TypeScript folder, so a model name the core or another module already uses is refused.
- Migrations only go forward. Write a new one instead of editing one that may have run.
- Generated English strings still need their Japanese translations; `npm run translations:check` fails until they have them.
- `--no-generate` (on `make:resource` and `make:model`) skips formatting and the generated types and routes; run `npm run types:generate` and `npm run routes:generate` yourself afterwards.

## See also

- [The module system](module-system.md), [Writing tests](writing-tests.md), [Getting started](../getting-started.md#everyday-commands), [The module API](../module-api.md#writing-a-module)
- [scripts/make.mjs](../../scripts/make.mjs), [scripts/make-module.mjs](../../scripts/make-module.mjs), [scripts/make-page.mjs](../../scripts/make-page.mjs), [scripts/make-resource.mjs](../../scripts/make-resource.mjs), [scripts/make-migration.mjs](../../scripts/make-migration.mjs)
