# Multi-site

One installation can serve several sites, each on its own host names, with its own pages, posts, menus and settings. A single-site installation needs no setup: everything belongs to the default site, which answers on every host.

Host resolution, per-site content and settings, roles per site, media per site and a site switcher all work. The [design and status](../multi-site.md#status) says what each site keeps of its own.

## In the admin

**Switch sites.** When you work on more than one site, a **Site** switcher shows in the admin header. Choosing a site stores it in your session; every admin screen then reads and writes that site only. Admins work on every site; other staff work on each site where their role opens the admin.

**Roles per site.** Someone's role (Admin → Users) applies on every site by default. To give them a different role on one site, an admin opens their account and picks it under **Roles on each site**: for example *Editor* on the shop and *User* everywhere else. Permission checks use the role on the site being worked on. Admins are admins on every site, so the admin role can't be given per site.

**Add a site.** Admins open Admin → System → **Sites** and choose **New site**. Give it a name, a key (lowercase letters, numbers and dashes), its host names one per line, the languages it offers and whether it shares the media library. Then point the host names' DNS at the site service. Each host name belongs to one site. The same screen edits a site later. Sites can't be deleted from the admin.

What each site has of its own: pages and entries of every type and their slugs, menus, settings (name, tagline, fonts, module settings), languages, tags, the audit log, its page cache, sitemap and feeds, and search results. Media is per site or shared, as the site chooses. Users are shared: one account signs in everywhere, with a role per site where one is set.

## Settings

No environment settings. A site is a row in `sites`: `key` (`default`, `shop`), `name`, `hosts` (a JSON list such as `["shop.example.com", "www.shop.example.com"]`), `locales` and `default_locale` (empty for the app's `APP_LOCALES` and `APP_LOCALE`), and `shared_media`. Admin → System → Sites edits all of them.

## For developers

**Add a site** without the admin, for example in a seeder, with SQL (Postgres or SQLite):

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

**How a request gets its site.** The `sites::resolve_site` middleware picks the site by the request's host (lower-cased, port removed); a host no site lists falls back to the default site. The admin uses the site stored in the session by `PUT /admin/current-site`. Console commands and queued jobs run on the default site, except that a queued job keeps the site of the request that dispatched it. The scheduled tasks that work on content loop over every site: the pages module's `pages:prune` empties each site's trash and `pages:publish-scheduled` refreshes each site whose scheduled pages went live.

**Query through the current site.** Every per-site model has `on_site()`, a query already filtered to the current site. `Page::live()`, `settings::current` and `settings::put` start from it:

```rust
use cms_module_pages::models::Page;
use cms_kernel::support::sites;

let pages = Page::on_site().filter(Page::deleted_at.is_null()).count().await?;
let site_id = sites::current_id();
```

Never call `Page::query()`, `Page::find()` or `db::table("pages")` for content. A test (`site_9` in [modules/pages/tests/multi_site.rs](../../modules/pages/tests/multi_site.rs)) fails if any file outside the models does.

Behind that, writes are stamped with the current site, an update or delete of another site's row is refused, and route parameters naming a per-site row (`{page}`, `{menu_item}`) answer `404` when the row belongs to another site.

## Limits and gotchas

- Users are shared. One account signs in on every site.
- Admins (the built-in `admin` role) belong to every site, so the admin role can't be given per site.
- A site's languages come from the app's `APP_LOCALES`. A site can offer fewer, not others.
- Search keeps one index for every site and filters results by the current site.
- Sites can't be deleted from the admin.

## See also

- [Multi-site design and status](../multi-site.md), the SITE rules in [Business rules](../business-rules.md#sites)
- [src/support/sites.rs](../../src/support/sites.rs), [src/models/site.rs](../../src/models/site.rs), [src/http/handlers/admin/sites.rs](../../src/http/handlers/admin/sites.rs), [src/http/handlers/admin/current_site.rs](../../src/http/handlers/admin/current_site.rs), [resources/js/admin/components/SiteSwitcher.vue](../../resources/js/admin/components/SiteSwitcher.vue)
