# Content

## Pages

Pages have a title, slug, excerpt, Markdown body and status (`draft` or `published`). Published pages live at `/pages/{slug}`.

- **Revisions:** every save snapshots the previous version; the editor lists the last 20 and can restore one.
- **Trash:** deleting moves a page to the trash for 30 days, then `cms:prune` removes it for good.
- **Approval:** roles with `pages.edit` but not `pages.publish` can't change a live page directly. Their edits (and translation edits and restores) become a *pending change* that a publisher approves or rejects; the author can withdraw it. Approval re-checks the slug. Drafts are edited directly.
- **Editing together:** the editor shows who else has the page open and warns when one of them saves (see [Realtime](realtime.md)).

## Translations

Each extra language in `APP_LOCALES` gets a tab in the editor. A translation has its own title, slug, excerpt and body and lives at `/{locale}/pages/{slug}`. Publishing and the trash follow the original page. The sitemap includes `hreflang` alternates.

## Markdown

Bodies are rendered and sanitized on the server ([markdown.rs](../src/support/markdown.rs), `ammonia` allowlist). Raw HTML and scripts are stripped. The editor's preview calls the same renderer.

## Media

Uploads ([media.rs](../src/http/handlers/admin/media.rs)) are checked to be real images, re-encoded (metadata stripped) and stored as `original`, `large` and `thumb` under `media/{dir}/`. Each upload gets its own folder, so files are never rewritten and can be cached forever.

- Stored on `MEDIA_DISK` (`public` locally, or `s3` for any S3-compatible store), served from `/storage` or `MEDIA_URL`.
- In page bodies, media-library images get `srcset`, `sizes`, width/height and lazy loading ([responsive_images.rs](../src/support/responsive_images.rs)).
- The editor's image picker inserts them.
- Deleting media removes the files, but browsers and any CDN may keep copies for up to a year (they're sent as `immutable`): purge the CDN when you delete something sensitive.

## Search

`/search?q=…` (the magnifier in the header) searches live pages: titles first, then excerpts and bodies. Visitors search in their language: matching translations come first, then pages matching in the original language, shown in the visitor's language when translated. Results show a plain-text snippet with the match highlighted, and result pages are `noindex`.

It uses the framework's search with `SEARCH_ENGINE=database` (case-insensitive `LIKE`, no extra service). For typo tolerance or many thousands of pages, switch to Meilisearch or Typesense with environment variables; the code doesn't change, and only live pages are indexed ([page.rs](../src/models/page.rs), [search.rs](../src/http/handlers/search.rs)).

## Contact form

`/contact` is a ready-made contact form (link it from a menu). Messages are kept in an inbox at `/admin/messages` (permission `messages.read`), with unread ones marked, and emailed to Settings → Contact email when one is set; replying to the email answers the sender. Bots are kept out by the honeypot and timing check used on sign-up, and a rate limit ([contact_messages.rs](../src/http/handlers/contact_messages.rs)).

## Menus

The site has a main menu (header) and a footer menu, edited at `/admin/menus` by roles with `menus.manage`. Each item links to a CMS page or a URL, has a label per language, and can open in a new tab; arrows reorder items. Page links follow the page: its current slug, the visitor's language version, and they disappear while the page isn't live. Menus are part of the content cache and every site page receives them in the shared `menus` prop ([menus.rs](../src/support/menus.rs)). Until the main menu has items, the header shows a Home link.

## Site settings

Site name, tagline, contact email and footer text are stored in the database and edited at `/admin/settings`.

## Page cache

The public site caches the home list (per language), each page's rendered body and language links, and the sitemap ([content_cache.rs](../src/support/content_cache.rs)). Keys include a content version that any page or translation write bumps, so changes show on the next request. Drafts previewed by staff are never cached. Use a shared `CACHE_STORE` (Redis or database) with more than one site container.

## SEO

`/sitemap.xml` (with `hreflang`) and `/robots.txt`. Every public handler sets the `<title>` (`Page · Site name`) and description on the server with `seo::describe` ([seo.rs](../src/support/seo.rs)), so crawlers see them without JavaScript; drafts previewed by staff get `noindex`. Canonical, Open Graph and Twitter tags come from [SeoHead.vue](../resources/js/site/components/SeoHead.vue). Structured data (JSON-LD) is rendered on the server too: `WebSite` and `Organization` on the home page, and an `Article` with dates and a breadcrumb trail on every live page (`seo::describe_site`, `seo::describe_article`).

## Old addresses

Renaming a page or translation keeps its old address working: the old slug is stored in `page_redirects` and answers with a `301` to the current address. It works whatever changed the slug (a save, an approved change, a restored revision), because a listener on the model's update records it ([listeners/mod.rs](../src/listeners/mod.rs)). Redirects only lead to live pages.
