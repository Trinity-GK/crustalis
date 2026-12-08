# Content types

Pages are not the only kind of content: a site also wants blog posts, events, case studies. Each
**content type** has its own address on the site, its own permissions and its own extra fields, and
shares everything else with pages.

## Decision: types are declared in Rust, items are stored as pages

We considered two designs:

- **(a) Admin-defined types** stored in the database, with field schemas edited in the admin, as in a
  headless CMS.
- **(b) Code-defined types** declared in Rust (`src/support/content_types.rs`), with a generic admin
  screen and site rendering.

We chose **(b)**, and store every item of every type as a row in the `pages` table with a
`content_type` column and a `fields` column holding the type's extra fields as JSON.

### Why

**Security.** In (a) an admin edits a schema the server then trusts: field kinds, limits, URL
prefixes, and sooner or later templates. A schema editor is an admin-supplied program, and every
renderer has to defend against it. In (b) the schema is code that went through review: field kinds
are a closed Rust enum, each kind has a fixed server-side validator and a fixed renderer, and the site
never renders admin-supplied HTML (bodies still go through `markdown::to_safe_html`). Unknown field
keys are rejected, not stored.

**Permissions.** Each type has its own five permissions (`posts.view`, `posts.create`, `posts.edit`,
`posts.publish`, `posts.delete`), real `Permission` variants that the roles editor lists. In (a)
permissions would have to be strings minted at runtime, which nothing can check at compile time.

**Reuse of the page machinery.** Because an item *is* a `Page` row, it gets, without any new code:
revisions and restore, scheduled publishing, the trash, translations (`page_translations`), tags,
slug redirects (`PageRedirect`), site search (the `Page` search index), webhooks, the content cache
invalidation, OG images and JSON-LD. A separate table per type (or one generic `entries` table) would
have needed a parallel copy of each.

The only thing that differs per type is **where an item lives**: `Page::url_in` asks the item's
type for its address (`/pages/{path}` for pages, `/blog/{slug}` for posts, with `/{locale}/…` for
translations). Every list that builds links — sitemap, feeds, search, menus, webhooks, redirects —
goes through it, so posts appear in all of them at their own address.

**Performance and SEO.** Same queries and indexes as pages (one extra indexed column); detail pages
are cached in the content cache under the same keys; titles and descriptions are set on the server
with `seo::describe`; the list page is cached per locale and page number.

**Modules.** A module can declare a type the same way the core does, as a `ContentType` constant;
wiring a `Module::content_types` hook is a small follow-up and needs no schema change.

### What we gave up

- Adding a type needs a deploy. For a security-focused CMS that's the point: a new type is a code
  review, not a settings change.
- Slugs are unique across all types, since they share a column. Posts and pages can't both use
  `about`.
- Extra fields are not part of revisions or translations yet; the title, excerpt and body are.
- Edits by someone who can't publish a type are refused on a live item, rather than sent for
  approval as page edits are.

## How it works

| Piece | Where |
| --- | --- |
| Type registry, field kinds, field validation | `src/support/content_types.rs` |
| Storage | `pages.content_type`, `pages.fields` (migration `2026_12_14_000000_add_content_types_to_pages`) |
| Permissions | `Permission::Posts*` in `src/models/role.rs`; `PagePolicy` asks the item's type |
| Admin CRUD | `src/http/handlers/admin/entries.rs`, `/admin/content/{type}`, `resources/js/admin/pages/admin/entries/` |
| Site | `src/http/handlers/entries.rs`: `/blog`, `/blog/{slug}`, `/{locale}/blog/{slug}` |

### The Posts type

| Field | Kind | Rules |
| --- | --- | --- |
| Title, slug, excerpt, body, tags, status, publish time | shared with pages | as for pages |
| Byline | text | optional, at most 120 characters |
| Last reviewed | date | optional, `YYYY-MM-DD` |

The publish time is the post's date: the list is ordered by it and the detail page shows it.

### Adding a type

1. Add a `ContentType` constant to `src/support/content_types.rs` and list it in `ALL`.
2. Add its five `Permission` variants.
3. Add its site routes (list and detail) in `site()`, pointing at `entries::index`/`entries::show`
   with the type.
4. Add Japanese for its labels.
