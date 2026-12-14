# Examples

The `examples` module is one small, working demo per feature, meant to be read next to its source and copied from: a public page at `/examples` and staff-only demos under **Admin → Examples**. It is also the reference for most module hooks. It's off unless `EXAMPLES_ENABLED=true`, so production has no such routes.

## In the admin

1. Set `EXAMPLES_ENABLED=true` in `.env` and restart. For the live demos, run the WebSocket server too ([Live updates](live-updates.md)).
2. Open **Admin → Examples**. Each demo lists the files it's made of:

| Demo | Shows |
| --- | --- |
| Live props | A counter every open copy reloads, with no WebSocket code in Vue |
| Events and connection status | `useRealtime`, `to_others()`, a public broadcast, `useConnectionStatus` |
| Chat | History, live messages, who's online, typing indicators through whispers |
| Presence | A `usePresence` member list |
| Forms with live validation | Precognition against one set of Rust rules |
| Typed requests | `useHttp` with a response type generated from Rust, and typed routes |
| Email templates | Where the email module's template editor, style and versions are, how a module sends a template email, and trying unsubscribing, the suppression list, bounces, and a newsletter campaign with its counts (needs the email module) |
| Content modelling | Where the module's content features show up and how to try them: recipes, types and globals defined in Admin → Content model, page fields, a content check, a block and an AI tool |
| Interface building blocks | `PageMeta`, `PageActions`, `ClientOnly`, `LocalTime`, `Placeholders`, `t()`, `route()` |

**Module settings.** **Admin → Settings → Examples** has **Introduction** (shown at the top of `/examples`) and **Recent pages to list** (1–10, default 3).

**Page fields.** Every page form gets an **Examples** section with **Feature on the examples page**, **Subtitle** and **Tone**. `/examples` shows the subtitle and the featured flag of its recent pages.

**Recipes.** A content type of the module's own, under **Admin → Recipes** and at `/recipes` on the site. Its fields use each kind once: serves (text), minutes (number), vegetarian (yes/no), difficulty (choice), photos (media), related recipes (references), source (link), card colour, cost per serving (money) and tips (Markdown), and ingredients, a group whose entries each have an amount, an ingredient and whether it can be left out. Recipes can be translated in their editor's language tabs and keep revisions like pages. Five permissions (`examples.recipes_view` … `_delete`) decide who sees and edits them.

**AI tool.** With the mcp module on, an assistant gets `examples_recipes_find`: recipes by cooking time and whether they're vegetarian.

**Over the API.** Like every content type, recipes are at `/api/v1/content/recipe` ([API](api.md#for-developers)): a token with `pages:read` lists and reads them for someone with `examples.recipes_view`, and `pages:write` creates and changes them for someone with the recipe permissions to match. A recipe's fields go in `fields`, as the AI tools take them.

**Globals.** `/examples` shows the `company` global (phone and opening hours) when the site has one; the demo seeder adds it. Edit it under **Admin → Globals**.

**Public pages.** The module lists `/examples` as a page it serves to visitors (`Module::public_pages`), under its own group, so the [sitemap](sitemap.md) includes it; **Admin → Settings → Sitemap** shows it under **Examples**, where staff can leave it out. A module only describes its pages: it needs nothing from the sitemap or seo modules.

**Response cache.** With the response_cache module, the module offers `/examples` to cache (`Module::cacheable_routes`): tick it under **Admin → Settings → Response cache**, then reload `/examples` without signing in. "Built by the server at" stays put, and the response says `X-Response-Cache: hit`, until anything is saved. See [Response cache](response-cache.md).

**Permission.** **Send example announcements to the public site** (`examples.announce`) lets staff send announcements from the Events demo to everyone on `/examples`.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `EXAMPLES_ENABLED` | `false` (`true` in `.env.example`) | Serve `/examples` and Admin → Examples. Leave it off in production |
| **Introduction**, **Recent pages to list** (Admin → Settings → Examples) | empty, `3` | What `/examples` shows |

Remove it with `npm run module:remove examples`. It stores nothing outside the cache and its settings. CI removes it and checks that the site still builds and passes its tests.

## For developers

What to read for each hook, all in [modules/examples/src/lib.rs](../../modules/examples/src/lib.rs):

| Hook | Example |
| --- | --- |
| `content_types` | `RECIPE`: a type with one field of each kind ([Content types](../content-types.md#field-kinds)) |
| `tools` | `examples_recipes_find` in [tools.rs](../../modules/examples/src/tools.rs): a read-only AI tool to copy from |
| `settings` | `SETTINGS`: a long text and a number |
| `page_fields` | `PAGE_FIELDS`: a toggle, a text and a choice |
| `blocks` | A `testimonial` block |
| `block_types` | The testimonial's form in the visual editor: a quote and an author |
| `content_checks` | `examples-placeholder`: a warning for "lorem ipsum" left in a body |
| `checks` | A warning when `EXAMPLES_ENABLED` is on without `APP_DEBUG` |
| `channels` | A private `examples` channel and two presence channels for staff |
| `permissions` | `examples.announce` and the five recipe permissions |
| `api_routes` and `ApiHooks` | `POST /api/v1/examples/announcements` in [api.rs](../../modules/examples/src/api.rs), with its own `examples:announce` scope: works once staff let the API write to `examples` ([API](api.md#for-developers)) |

The block, written in a page body:

````markdown
```testimonial
quote: It just works.
author: A happy reader
```
````

renders as `<figure class="examples-testimonial">` with the quote and author escaped. The site page reads the module's settings and page fields like this ([site.rs](../../modules/examples/src/site.rs)):

```rust
let settings = cms_kernel::modules::settings::of("examples".to_owned()).await?;
let pages = CmsPage::live()
    .order_by(CmsPage::published_at.desc())
    .limit(settings.number("recent_pages").clamp(1, 10) as u64)
    .get()
    .await?;

for page in pages {
    let fields = cms_module_pages::hooks::fields::of(page.id, "examples").await?;
    let subtitle = fields.text("subtitle");
    let featured = fields.toggle("featured");
}
```

The site demo also shows `seo::describe` for a server-rendered title, and Markdown rendered with `markdown::to_safe_html` and `responsive_images::enhance`.

## Limits and gotchas

- With `EXAMPLES_ENABLED` off, `/examples` and `/admin/examples/*` are `404` and the sidebar has no Examples entry. The `checks` warning shows on Admin → System and in `doctor` when it's on without `APP_DEBUG`.
- The block and page fields work whenever the module is installed, on or off, so pages using them don't change shape.
- The click counter and the chat's last 50 messages live in the cache; the form demo validates but saves nothing.

## See also

- [Examples](../examples.md), [Modules](../modules.md), [Realtime](../realtime.md) and EX rules in [Business rules](../business-rules.md#examples)
- [modules/examples/src/lib.rs](../../modules/examples/src/lib.rs), [modules/examples/src/site.rs](../../modules/examples/src/site.rs), [modules/examples/src/admin](../../modules/examples/src/admin)
