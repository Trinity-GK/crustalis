# Multi-site

One installation can serve several sites, each on its own host names, with its own pages, menus and settings. A single-site installation needs no configuration: everything belongs to the default site, which answers on every host.

This document is the design. The [status](#status) section says what is built and what remains.

## Sites and host names

- A site is a row in `sites`: a `key` (`default`, `shop`), a name, and the host names it answers on (`hosts`, a JSON list such as `["shop.example.com", "www.shop.example.com"]`).
- The migration that adds sites creates the **default site** (id 1, key `default`) and moves every existing page, menu item and setting into it, so upgrading changes nothing visible.
- A request's site is chosen by its host name (`Host`, lower-cased, port removed) by the `ResolveSite` middleware, before anything else that reads content. A host no site lists falls back to the default site, which is what keeps a single-site installation working with no configuration.
- The admin service answers on its own host, so it doesn't pick a site by host. It works on the site stored in the session (`admin_site`), which the site switcher changes; without one it uses the default site.
- Console commands, scheduled tasks and queued jobs run on the default site unless they set one. The core's scheduled tasks that work on content loop over the sites with `sites::ids()`, `sites::enter(id)` for each, and `sites::leave()` at the end: the pages module's `pages:prune` empties every site's trash, `pages:publish-scheduled` refreshes each site whose scheduled pages went live, and the link checker (`links:check`) checks each site's links against that site's pages. A queued job starts with the site of the request that dispatched it, because the site lives in the request's context values, which queued jobs inherit.

## Each site's address

Absolute links (canonical links and `og:url`, the sitemap, robots.txt, feeds, webhooks, links in notices and emails) use the address of the site they're about:

- The default site's address is `SITE_URL` (else `APP_URL`).
- Another site's is its first host name, on `SITE_URL`'s scheme (`https://shop.example.com`). List the name visitors should see first.
- In a request, and in the jobs it dispatches, `seo::site_base()` is the current site's address: the request entered it, and keeps its address in the request's context. So is it in a command that loops over `sites::ids()` and `enter`s each, as the reminder commands do. Code that builds a link to a row of a known site, such as a notice about a member's entry, uses `sites::url_of(row.site_id)`, which also works in console commands.
- The shared `links.site` prop is the current site's address, so the site's own pages build canonical links on it.
- Emails name and link to the site they're sent for in their header: the layout calls `site_title()` (the name under **Admin → Settings → General**, else `APP_NAME`) and `site_address()` as it renders, which happens where the email is sent.
- Links into the admin that staff follow from an email, a browser notification or a chat message are built with `sites::admin_link(path)`: on `ADMIN_URL` (else `APP_URL`), and with more than one site, naming the site (`/admin/messages/12?site=2`). Notices name it for you (`notices::send`). Opening such a link moves the admin to that site for someone who works on it, as the switcher would; for anyone else the row stays a `404`.
- Notices for a permission reach everyone who holds it on the site: staff everywhere, and people given a role on that site only.

## One place that scopes every query

Isolation is a security property, so it must not depend on every handler remembering a filter. Laravel for Rust has no global query scopes, so the app keeps a few choke points, all in `src/support/sites.rs` and the models, and nothing else:

1. **Rows named in the URL**: the `resolve_site` middleware (web and API groups, after routing) looks up every route parameter that names a per-site row (`{page}`, `{menu_item}`, `{third_party_script}`, and `{revision}` and `{page_change}` through their page; the list is `SCOPED_PARAMETERS`, and modules add theirs with `Module::site_scoped`) and answers `404` if the row belongs to another site, before any handler or route model binding runs. `404`, never `403`, so IDs don't reveal what other sites hold.
2. **Queries**: every per-site model has `on_site()`, a query already filtered to the current site, and the model's helpers (`Page::live()`, `settings::current`, `settings::put`) start from it. Code never calls `Page::query()`, `Page::find()` or `db::table("pages")` for content: the test `site_9` fails if any file outside the models does.
3. **Writes**: the model's hooks (for most models, `cms_kernel::site_owned!(Model)`) stamp `site_id` with the current site on create, and refuse (`404`) an update or delete of another site's row during a request, so even a handler that forgot the checks above can't change another site's data.
4. **Policies**: `PagePolicy::view` and `update` also refuse other sites' pages, as a second line for code that loads a page some other way.

The current site comes from `sites::current_id()`, which reads the context value the middleware set, and falls back to the default site. Console commands and scheduled tasks have no site: they read the default site, and the write hooks don't restrict them, so maintenance (pruning, path rebuilds) can touch every site.

## What each site has

| Data | Per site | Notes |
| --- | --- | --- |
| Pages and entries of every content type | yes | `pages.site_id`; slugs are unique per site, so `/about` can exist on each |
| Menus | yes | `menu_items.site_id` |
| Settings (name, tagline, fonts, module settings…) | yes | `settings` is keyed by `(site_id, key)` |
| Theme settings | yes | stored in settings |
| Languages | yes | `sites.locales` (comma-separated, from the app's `APP_LOCALES`; empty for all) and `sites.default_locale` (the language its pages are written in first; empty for `APP_LOCALE`). Code reads them through `i18n::locales()`, never `LocaleConfig` directly |
| Media | per site, or shared | `media.site_id` and `media_folders.site_id`, null meaning shared with every site; `sites.shared_media` chooses which new uploads get |
| Translations and old addresses | yes | `page_translations.site_id`, `page_redirects.site_id` |
| Revisions and changes | yes | follow their page, also when named by ID |
| Tags | yes | `tags.site_id`: a tag of the same name on each site is its own tag, with its own list |
| Audit log | yes | `audit_logs.site_id`: each site's admin shows what was done on it |
| Webhooks and CSP reports (modules) | yes | `webhooks.site_id` (a webhook hears only its site's pages), `csp_reports.site_id` |
| Third-party scripts | yes | `third_party_scripts.site_id` |
| Redirects and the 404 log (redirects module) | yes | `redirects.site_id`, `not_found_paths.site_id`; the same path can redirect differently on each site |
| Forms and their submissions, contact messages | yes | `forms.site_id`, `contact_messages.site_id` (the site a message was sent on) |
| Content cache, sitemap, feeds, OG images, search | yes | cache keys carry the site id; search filters by `site_id` (one index for every site) |
| Broken links (link checker) | yes | `links.site_id`: `/about` is a different page on each site |
| Analytics | yes | `site_id` on `page_views` and the daily totals; each site's overview shows its own |
| Newsletter | yes | `site_id` on subscribers (the same address can subscribe on each site), tags and campaigns; emails link to the subscriber's own site and use its email templates |
| Users | shared | one account across sites |
| Roles | per site | `site_roles`: someone's role on one site, where it differs from their role everywhere (`users.role`); admins are admins on every site |

## Users and roles

An account is shared by every site, so a person signs in once. What they may do is per site: `site_roles` records a person's role on one site where it differs from their role everywhere else (`users.role`). Permission checks use the role for the site the request is for: the `site_roles` row if there is one, or else `users.role`. So a person with no row for a site keeps their usual role there, and someone who is staff everywhere can be made a plain user on one site. Admins (`users.role` is `admin`) are admins on every site and never need a row.

Some things belong to the whole installation, not one site, so a role for one site doesn't reach them: they need the permission on every site (`User::can_do_everywhere`, the `require_permission_everywhere` middleware). These are the email provider, the bounce and MJML compiler settings, backups and failed jobs, installing, updating and removing plugins, and editing or deleting roles. A manager may change a person only when the manager's permissions on this site are more than that person's on any site they have a role on, and may give only a role whose permissions they hold on every site. A role still held on some site can't be deleted, and renaming one renames it in `site_roles` too.

## Admin site switcher

The admin header shows a switcher when the user may work on more than one site. Choosing a site posts to `PUT /admin/current-site`, which checks that the person's role on that site opens the admin and stores the site in the session. Every admin screen then reads and writes that site only. The switcher keeps the person in the same section (from a page's editor they land on the other site's pages, since that page belongs to the first site) and asks first when a form on the screen has unsaved changes.

## Status

Built (the foundation):

- `sites` with the default site; existing pages, menu items and settings migrate into it.
- Host resolution for the site and API, the session's site for the admin, and the checks above for **pages** (and entries of every content type), **menus** and **settings**.
- Per-site content cache keys, so the home page, sitemap and feeds built through `content_cache` are per site.
- Slugs per site: `/about` can exist on every site. Pages are unique by `(site_id, slug)`, translations and old addresses by `(site_id, locale, slug)`; both take their page's site.
- Media per site: files and folders have a `site_id`, `null` meaning shared with every site (all files from before are shared). A site's library shows its own and the shared ones, and another site's own files can't be changed or deleted. `sites.shared_media` (on by default) chooses whether new uploads on a site are shared or its own.
- Languages, tags and the audit log per site, and every other row the [table above](#what-each-site-has) marks per site. The core's scheduled tasks loop over every site.
- Roles per site: Admin → Users → a person → **Roles on each site** (admins only) sets a role for one site, in place of their role everywhere else. Permission checks use the role on the site the request is for.
- Admin → System → **Sites** (admins only): add sites and change their name, key, host names, languages and whether they share the media library. Each host name belongs to one site; the default site also answers on every host no other site lists. Sites can't be deleted from the admin.
- A site switcher (`PUT /admin/current-site`) listing the sites each person works on, when there are two or more. The admin opens on the site chosen last, or the first one they work on.
- Tests (`modules/pages/tests/multi_site.rs`): host resolution and the default-site fallback; another site's pages can't be opened, saved, deleted, locked or copied by ID in the admin, and its menu links can't be changed or deleted; settings and menus differ per host; the API lists only its host's pages; people switch only to sites they work on; and no code queries content outside `on_site()`.

Nothing from the 1.2 plan remains.
