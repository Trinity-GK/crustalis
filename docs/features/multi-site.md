# Multi-site

One installation can serve several sites, each on its own host names, with its own pages, posts, menus and settings. A single-site installation needs no setup: everything belongs to the default site, which answers on every host.

**This is partly built.** Host resolution, per-site pages, menus, settings and caches, roles per site, and a site switcher work today. Per-site slugs, per-site media, and creating sites in the admin are planned; the [design and status](../multi-site.md#status) lists what remains.

## In the admin

**Switch sites.** When you work on more than one site, a **Site** switcher shows in the admin header. Choosing a site stores it in your session; every admin screen then reads and writes that site only. Admins work on every site; other staff work on each site where their role opens the admin.

**Roles per site.** Someone's role (Admin → Users) applies on every site. To give them a different role on one site, an admin opens their account and picks it under **Roles on each site**: for example *Editor* on the shop and *User* everywhere else. Permission checks use the role on the site being worked on. Admins are admins on every site, so the admin role can't be given per site.

**Add a site.** There's no screen for it yet. Add a row to the `sites` table with SQL or a seeder, with its host names as a JSON list (see [For developers](#for-developers)). Then point the host names' DNS at the site service.

What each site has of its own: pages and entries of every type, menus, settings (name, tagline, fonts, module settings) and its page cache, sitemap and feeds. Users are shared: one account signs in everywhere, and a user's role applies to every site.

## Settings

No environment settings. A site is a row in `sites`: `key` (`default`, `shop`), `name`, and `hosts`, a JSON list such as `["shop.example.com", "www.shop.example.com"]`.

## For developers

**Add a site** with SQL (Postgres or SQLite):

```sql
INSERT INTO sites (key, name, hosts, created_at, updated_at)
VALUES ('shop', 'Shop', '["shop.example.com","www.shop.example.com"]', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP);
```

Or in a test, as the api module's tests do:

```rust
use app::models::Site;
use laravel::model::create;

create!(Site {
    key: "shop",
    name: "Shop",
    hosts: r#"["shop.test"]"#
})
.await?;
```

**How a request gets its site.** The `sites::resolve_site` middleware picks the site by the request's host (lower-cased, port removed); a host no site lists falls back to the default site. The admin uses the site stored in the session by `PUT /admin/current-site`. Console commands, scheduled tasks and queued jobs run on the default site, except that a queued job keeps the site of the request that dispatched it.

**Query through the current site.** Every per-site model has `on_site()`, a query already filtered to the current site. `Page::live()`, `settings::current` and `settings::put` start from it:

```rust
use cms_kernel::models::Page;
use cms_kernel::support::sites;

let pages = Page::on_site().filter(Page::deleted_at.is_null()).count().await?;
let site_id = sites::current_id();
```

Never call `Page::query()`, `Page::find()` or `db::table("pages")` for content. A test (`site_9` in [tests/multi_site.rs](../../tests/multi_site.rs)) fails if any file outside the models does.

Behind that, writes are stamped with the current site, an update or delete of another site's row is refused, and route parameters naming a per-site row (`{page}`, `{menu_item}`) answer `404` when the row belongs to another site.

## Limits and gotchas

- Slugs are still unique across all sites.
- Media, tags, redirects, revisions, translations, previews, forms, contact messages, analytics and the audit log aren't scoped by site yet. Most follow their page, but their own list screens show every site's.
- The search index isn't filtered by site, and scheduled tasks (publishing, pruning) don't loop over sites yet.
- Languages are the same for every site.
- Admins (the built-in `admin` role) belong to every site.

## See also

- [Multi-site design and status](../multi-site.md), the SITE rules in [Business rules](../business-rules.md#sites)
- [src/support/sites.rs](../../src/support/sites.rs), [src/models/site.rs](../../src/models/site.rs), [src/http/handlers/admin/current_site.rs](../../src/http/handlers/admin/current_site.rs), [resources/js/admin/components/SiteSwitcher.vue](../../resources/js/admin/components/SiteSwitcher.vue)
