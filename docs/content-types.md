# Content types

Pages are not the only kind of content: a site also wants blog posts, events, case studies. Each
**content type** has its own address on the site, its own permissions and its own extra fields, and
shares everything else with pages.

## Decision: types are declared in Rust, items are stored as pages

We considered two designs:

- **(a) Admin-defined types** stored in the database, with field schemas edited in the admin, as in a
  headless CMS.
- **(b) Code-defined types** declared in Rust (`modules/pages/src/support/content_types.rs`), with a generic admin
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

**Modules.** A module declares a type the same way the core does, as a `ContentType` constant, and
lists it in `PageHooks::content_types` (see [A module's own type](#a-modules-own-type)).

### What we gave up

- Adding a type in code needs a deploy. Since 1.6 a site can also define simple types in the admin,
  within the limits below.
- Slugs are unique across all types of a site, since they share a column. Posts and pages can't both use
  `about`.
- Edits by someone who can't publish a type are refused on a live item, rather than sent for
  approval as page edits are. That covers its translations and restoring its revisions too.

## Types defined in the admin

Since 1.6, people who hold `content_model.manage` can add types under **Admin → Content model**, per
site, without a deploy. This revisits (a) above only as far as it stays safe. A stored definition
chooses from what the code already has; it never adds anything the server must trust:

- **Field kinds stay the closed enum.** A definition picks kinds and their limits (`max`, `min`,
  `options`, `types`, `many`, a group's fields), and `support::content_model::check` refuses anything
  outside the bounds the code sets: text at most 1,000 characters, Markdown at most 100,000, at most
  50 fields, 50 options, 20 fields in a group, groups that don't nest. Items are then checked by the
  same validators as a declared type's, and shown by the same renderers. There are no templates and
  no HTML in a definition.
- **Addresses can't hide the site's own.** A prefix is 3–40 lowercase letters, digits and dashes, not
  one of `RESERVED_PREFIXES` (a test checks that every route's first segment is in it), not shaped
  like a language code, and not another type's. Stored types are served by the web fallback route,
  so a real route always wins anyway.
- **Permissions are named after the key:** `content.{key}.view`, `.create`, `.edit`, `.publish` and
  `.delete`. Roles store them like any other permission; the roles editor lists them under "Content
  types", and a role keeps them if the type is removed and comes back.
- **What can't change:** the key, ever (it's stored on every item and names the permissions), and the
  prefix while the type has items (old links would break). Fields can change at any time; values that
  no longer fit stay stored but aren't shown, as with a declared type. A type is removed only once its
  items are gone, the trash included.

Definitions live in `content_models` (`ContentModel`), one row per type and site. Each server keeps
them in memory (`content_model::Registry`), reloads them when one is saved, and checks for changes
every few seconds, so every server serves a new type within moments. Built types are leaked once per
distinct definition, so memory stays bounded by the number of different definitions ever saved.

AI assistants define and remove them with `content_types_define` and `content_types_remove`.

### Globals

A **global** is a single set of fields per site with no page of its own: the company's address and
phone number, opening hours, the footer text, a promotion banner. It's defined next to the types
(Admin → Content model, `content_model.manage`) with the same field kinds and limits, and filled in
under **Admin → Globals** by people who hold `globals.edit`. Values are checked by the same
validators as an item's fields.

Every site page gets them as the shared `globals` prop, `{key: {field: value}}`, each value shown as
an item's field is: Markdown as sanitized HTML, a choice by its label, files and items looked up, a
group as a list of `{field: value}` entries. A template reads `page.props.modules.pages.globals.company?.phone` (the pages module shares them).

Text, long-text and Markdown fields have a copy per language; a field left empty shows the
original's. Visitors get the language the site speaks to them in (their choice, account or
browser), as the rest of the site's chrome does. The prop is cached with the content and refreshed
when a global or its values change.

Globals live in `content_globals` (`ContentGlobal`); the pages module's `support::globals` holds the rules. A global's
key never changes; removing it removes its values. They have no revisions or approvals: a change is
live at once and recorded in the audit log. AI assistants use `globals_list`, `globals_update`,
`globals_define` and `globals_remove`.

## How it works

| Piece | Where |
| --- | --- |
| Type registry, field kinds, field validation | `modules/pages/src/support/content_types.rs` |
| Field inputs in the admin, fields on the site | `modules/pages/resources/js/admin/components/ContentFields.vue`, `modules/pages/resources/js/site/components/TypeFields.vue` |
| Storage | `pages.content_type`, `pages.fields` (migration `2026_12_14_000002_add_content_types_to_pages`) |
| Permissions | `POSTS_*` in `modules/pages/src/permissions.rs`; `PagePolicy` asks the item's type |
| Admin CRUD | `modules/pages/src/admin/entries.rs`, `/admin/content/{type}`, `modules/pages/resources/js/admin/pages/admin/entries/` |
| Site | `modules/pages/src/site/posts.rs`: `/blog`, `/blog/{slug}`, `/{locale}/blog/{slug}` |

### Field kinds

A type's fields are a list of `Field::new(key, label, kind)`. Each kind has one validator
(`content_types::accept`), one input in the admin (`ContentFieldInput.vue`) and one way it's shown on
the site (`TypeFields.vue`); values are stored as typed JSON in `pages.fields`.

| Kind | Stored as | Rules | In the admin | On the site |
| --- | --- | --- | --- | --- |
| `Text { max }` | string | one line, at most `max` characters | text input | under the title |
| `LongText { max }` | string | at most `max` characters, line breaks kept | text area | a section after the body |
| `Markdown { max }` | string | at most `max` characters | the Markdown editor | a section, rendered and sanitized like a body |
| `Number { min, max }` | integer | a whole number in range | number input | under the title |
| `Toggle` | `true`, or nothing | yes or no | switch | "Yes" under the title when on |
| `Date` | `YYYY-MM-DD` | a real date | date input | under the title, in the reader's language |
| `DateTime` | `YYYY-MM-DDTHH:MM` | a real date and time, without a time zone (seconds dropped) | date and time input | under the title, in the reader's language |
| `Choice { options }` | the option's value | one of `options` (`(value, label)`) | select | the option's label |
| `Media { many }` | id, or list of ids | files in the site's media library; up to 50 | library picker, reorderable | images (responsive) or file links |
| `Reference { types, many }` | id, or list of ids | items of this site of `types` (any when empty), not itself; up to 50 | search by title, reorderable | links to the items that are live |
| `Link` | string | `https://`, `http://`, `mailto:` or a path on the site | text input | a link under the title |
| `Colour` | `#rrggbb` | six hex digits, stored lowercase | colour picker | a swatch under the title |
| `Location` | `{lat, lng, name?, address?}` | both coordinates in range (rounded to six decimals), a name up to 200 and an address up to 300 characters | name, address and coordinates; with the `maps` module, a map and address search | the name and address; with `maps`, a map beside them |
| `Phone` | `"+31201234567"` (E.164) | a valid number; without a `+`, read in the site's country (up to 40 characters typed) | a phone input | in the site's country's format, or the international one for another country's number, as a `tel:` link |
| `Money` | `{amount, currency}`, the amount in the currency's smallest unit | one of 43 currencies; an amount as text in the main unit (`"19.99"`, `"19,99"`) or a whole number of minor units, with no more decimals than the currency has | an amount and a currency | `Intl.NumberFormat` in the reader's language |
| `Address` | `{street?, city?, region?, postal_code?, country?, lat?, lng?}` | the street up to three lines and 300 characters, city and region 100, postal code 20, a known two-letter country; coordinates as for `Location` | the five parts and a country menu; with `maps`, **Put it on the map** | the lines in the country's order, and the country when it isn't the site's; with `maps`, a map |
| `Hours` | `{week: {mon: [["09:00","17:00"]], …}, exceptions: [{date, hours}]}` | up to four spans a day that don't overlap (a span ending before it starts goes past midnight), up to 100 real dates | a week of times and dates that differ | open now and when that changes, in the site's time zone; the week; the coming exceptions; `LocalBusiness` structured data |
| `Group { fields, max }` | list of objects | up to `max` entries, each checked against `fields` (any kind but another group) | a list of entries with add, remove and reorder | a section with one block per entry |

An empty value isn't stored. A value saved before its field changed kind is kept but not shown.

A group is for repeated structured content, such as a recipe's ingredients or a team page's
people. Its errors name the entry and the field (`fields.ingredients.2.ingredient`), so the form puts
them next to the input. A required field inside a group is required in each entry; an entry left
completely blank is dropped rather than refused, so an unused "Add an entry" never blocks a save.
`.required()` on the group itself asks for at least one entry. Files and items named in a group's
entries count as uses and get previews like top-level ones.

Fields are part of an item's history: each revision keeps them, and restoring one brings them back.
Revisions from before 1.6 have none and leave the current values alone. In a translation, text,
long text and Markdown fields have their own copy, edited in the item's language tab; an empty one
shows the original's. A group with any text field is translated whole: a new translation starts
from the original's entries, and once saved its list (entries, order and all) replaces the
original's for readers in that language. Every other kind is shared by all languages. Module page fields
([modules.md](modules.md)) are kept in a page's revisions too, and a writer's changes to them wait for
approval with the rest of the page.
Files in `Media` fields count as uses of the file under Admin → Media.

### The Posts type

| Field | Kind | Rules |
| --- | --- | --- |
| Title, slug, excerpt, body, tags, status, publish time | shared with pages | as for pages |
| Byline | text | optional, at most 120 characters |
| Last reviewed | date | optional, `YYYY-MM-DD` |

The publish time is the post's date: the list is ordered by it and the detail page shows it.

### A module's own type

A module lists its types in the `content_types` hook. The examples module's recipes
([modules/examples/src/lib.rs](../modules/examples/src/lib.rs)) are the model to copy:

```rust
pub const RECIPE: ContentType = ContentType::new(
    "recipe",            // key: /admin/content/recipe, `pages.content_type`
    "Recipe",            // singular and plural labels, translated through the module's catalogs
    "Recipes",
    "recipes",           // site prefix: /recipes, /recipes/{slug}, /{locale}/recipes/{slug}
    "i-lucide-chef-hat", // sidebar icon, bundled at build time (the build scans modules' Rust for it)
    [
        Permission::Module("examples.recipes_view"),
        Permission::Module("examples.recipes_create"),
        Permission::Module("examples.recipes_edit"),
        Permission::Module("examples.recipes_publish"),
        Permission::Module("examples.recipes_delete"),
    ],
)
.fields(&[
    Field::new("serves", "Serves", FieldKind::Text { max: 40 }),
    Field::new("minutes", "Minutes", FieldKind::Number { min: 1, max: 1440 }),
    Field::new("photos", "Photos", FieldKind::Media { many: true }),
    Field::new("related", "Related recipes", FieldKind::Reference { types: &["recipe"], many: true }),
    Field::new("ingredients", "Ingredients", FieldKind::Group {
        fields: &[
            Field::new("amount", "Amount", FieldKind::Text { max: 40 }),
            Field::new("ingredient", "Ingredient", FieldKind::Text { max: 120 }).required(),
        ],
        max: 50,
    }),
    // `.required()` makes a field required.
]);

// Registered with `extensions.add::<dyn PageHooks>(self)` in the module's `extend`.
impl PageHooks for Examples {
    fn content_types(&self) -> &'static [ContentType] {
        &[RECIPE]
    }
}
// List the five permissions in `Module::permissions` too, so the roles editor offers them.
```

With the module switched on, the pages module does the rest:

- **Admin:** the list and editor at `/admin/content/{key}`, and a sidebar entry for people who hold
  the type's view permission (the pages module's shared prop `modules.pages.content_types`).
- **Site:** `/{prefix}` lists the newest 50 live items (`entries/Index`), `/{prefix}/{slug}` and
  `/{locale}/{prefix}/{slug}` show one ([content_lists.rs](../modules/pages/src/site/content_lists.rs)).
  A type built with `.own_list()` leaves `/{prefix}` to its module, which serves its own list there
  (the events module's `/events` is a list and a calendar).
  A type built with `.own_fields()` shows its fields in its module's page section, so the item's
  page leaves out the generic list of them.
- Everything items share with pages: revisions, translations, tags, search, the sitemap, the calendar
  and the content checks.

Switched off, the module's items stay in the database with their type but leave the site (`404`,
also at their `/pages/…` address) and the admin.

### Adding a core type

1. Add a `ContentType` constant to `modules/pages/src/support/content_types.rs` and list it in `CORE`.
2. Add its five permissions to `modules/pages/src/permissions.rs`: constants, `DECLARED` with their labels, and the keys' prefix in `PREFIXES`.
3. Add a site handler like `posts.rs` (in `modules/pages/src/site/`) and its three routes (list,
   item, translated item) in the pages module's `site_routes`. `content_lists` serves modules'
   and defined types only.
4. Add a sidebar entry next to **Posts** in the pages module's `resources/js/admin/nav.ts`,
   pointing at `/admin/content/{key}`.
5. Add Japanese for its labels.
