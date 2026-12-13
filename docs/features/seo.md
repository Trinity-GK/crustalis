# SEO and sitemaps

Search engines and link previews read the server's HTML and don't run JavaScript. So every public page's title, description, canonical address, Open Graph and Twitter tags and structured data (JSON-LD) are rendered on the server. The **seo** module, installed by default, serves `/sitemap.xml` and `/robots.txt` and adds the structured data. The site also has a generated share card for each page (the **og_images** module, installed by default), and keeps renamed pages' old addresses working.

## In the admin

**Search and sharing.** Each page and post has an optional **Search and sharing** section in its form:

| Field | Falls back to |
| --- | --- |
| **Search title** (up to 120 characters): "Shown in search results and link previews." | The page's title |
| **Meta description** (up to 300 characters) | The excerpt, then the site's tagline |
| **Share image** (**Choose image** from the media library; **Remove** clears it) | The generated card at `/og/pages/{id}/card.png`, with the title (with the og_images module; without it, no image) |
| **Hide from search engines**: "Adds noindex and leaves it out of the sitemap. Visitors can still open it." | Off |

A translation uses its own title and excerpt rather than the original's search title and description, and shares the share image and the noindex switch.

The [Checks](approvals.md) panel warns about a search title over 60 characters, a missing description, and a description over 160 characters.

### Old addresses

Renaming a page or a translation keeps its old address working: the old slug is stored as a `PageRedirect` and answers with a `301` to the current address. Moving a page under another parent does the same for its whole path, and for everything below it. It works whatever changed the slug (a save, an approved change, a restored revision), because a listener on the model's update records it. Every earlier address points straight at the newest one, and redirects lead only to live pages: drafts and trashed pages stay `404`.

With the [redirects](redirects.md) module, these show under **Admin → Redirects → Renamed pages**, read-only.

## Settings

| Setting | Effect |
| --- | --- |
| `SITE_URL` | The site's public address, used for canonical links, the sitemap and structured data; falls back to `APP_URL` |
| `APP_LOCALES` | Each language version is in the sitemap with `hreflang` alternates |
| `SEO_ENABLED` | `true`. Off, `/sitemap.xml` and `/robots.txt` answer `404` and pages carry no structured data; titles, descriptions, `noindex` and share tags stay |

The site name and tagline come from [Site settings](site-settings.md).

## For developers

**Set the title and description in every public handler** with `seo::describe`. A Vue `<Head>` alone is invisible to crawlers. From the blog's list ([modules/pages/src/site/posts.rs](../../modules/pages/src/site/posts.rs)):

```rust
use crate::support::{content_cache, i18n, seo};

pub async fn index() -> laravel::Result<Page> {
    let locale = i18n::current();
    seo::describe(&i18n::trans("Blog"), None).await?;

    let posts = content_cache::remember(&format!("posts:{locale}"), async || {
        laravel::Result::Ok(serde_json::to_value(home::latest_of(&POST, &locale, LISTED).await?)?)
    })
    .await?;

    Ok(inertia::render("posts/Index", props! { posts }))
}
```

The title becomes `Blog · Site name`; an empty title gives the site name alone, and a missing description falls back to the tagline. From a module, the same functions are `cms_kernel::support::seo::…`.

Other helpers in [src/support/seo.rs](../../src/support/seo.rs):

| Function | Use |
| --- | --- |
| `seo::hide_from_search()` | Adds `noindex` (search results, previews of drafts) |
| `seo::page_seo(&page)` | The resolved title, description, image and noindex for a page, sent as its `seo` prop |

The search handler, for example, keeps its result pages out of search engines:

```rust
seo::describe(&i18n::trans("Search"), None).await?;
seo::hide_from_search();
```

Canonical, Open Graph and Twitter tags come from [SeoHead.vue](../../resources/js/site/components/SeoHead.vue) on the site, from the page's `seo` prop.

**Sitemap, robots and structured data** are the [seo module](../modules/seo.md) ([modules/seo](../../modules/seo/src/lib.rs)). `/sitemap.xml` lists the home page, live pages and posts (with `hreflang`), `/blog`, and tags that have live pages. It's built through the [page cache](page-cache.md). `/robots.txt` points at it. The structured data (`WebSite` and `Organization` on the home page, an `Article` with dates and a breadcrumb trail on live pages) comes through the `PageHooks::describe_page` hook, which the kernel asks for the home page and live pages, never for drafts staff preview. Any module can add to those pages' head the same way.

**Share cards.** `/og/site.png` and `/og/pages/{page}/card.png` are drawn on the server by the og_images module ([modules/og_images/src/cards.rs](../../modules/og_images/src/cards.rs)). It offers them through `PageHooks::share_image`: a page's own share image wins, then the first switched-on module's card. Without the module, a page with no share image of its own has no `og:image`, the Checks panel asks for one, and the server doesn't link resvg.

## Limits and gotchas

- Changes proposed for approval don't carry the search and sharing fields yet.
- The share image must be an image in the media library.
- Drafts previewed by staff get `noindex` and no structured data.
- Slugs are unique across the whole site, so an old slug can be reused by another page; that page then wins, and the redirect stops.

## See also

- [Content → SEO](../content.md#seo) and [Old addresses](../content.md#old-addresses), the SEO rules in [Business rules](../business-rules.md#search-engines-and-old-links)
- [src/support/seo.rs](../../src/support/seo.rs), [modules/seo/src/sitemap.rs](../../modules/seo/src/sitemap.rs), [modules/seo/src/structured_data.rs](../../modules/seo/src/structured_data.rs), [modules/pages/src/listeners.rs](../../modules/pages/src/listeners.rs), [modules/pages/resources/js/admin/components/SeoFields.vue](../../modules/pages/resources/js/admin/components/SeoFields.vue)
