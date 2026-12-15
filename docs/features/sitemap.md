# Sitemap

`/sitemap.xml` tells search engines which pages the site has. The **sitemap** module, installed by default, builds it from what every running module says it serves to visitors: the home page, live pages and posts in each language (with `hreflang` alternates), the list page of each content type that has live items, tags with live pages, the contact form, the events calendar, the bookings services, and any other module's public pages. Staff choose what to leave out and what to add. A new page is listed until someone leaves it out.

## In the admin

**Admin → Settings → Sitemap** (permission `sitemap.manage`; admins hold it) lists every public page, grouped as the modules list them: **Pages**, **Posts**, **Lists**, **Tags**, **Contact**, **Bookings** and so on, with the module's name under each heading. At the top: the sitemap's address and how many addresses it lists now (search engines read up to 50,000).

| Control | Effect |
| --- | --- |
| A page's checkbox | Leaves that page out, in every language. The choice follows the page through a new address. |
| **List this group and its new pages** | Off leaves the whole group out, pages added to it later included. |
| **Find a page by title or address** | Narrows the list. A group of more than 50 pages shows its first 50 until **Show all**. |
| **Addresses to add** | One address on this site per line, from `/` (`/landing`, `/promo?campaign=spring`), for pages no module lists. Up to 1,000; addresses with a host, spaces or backslashes are refused. |

**Save** keeps the choices for the site being edited (each site has its own) and shows in `/sitemap.xml` at once. The audit log records each change with the lists before and after.

Pages are never listed when they're drafts, scheduled, trashed, or hidden from search engines (**Hide from search engines** in the page form), whatever is chosen here.

## Settings

| Setting | Effect |
| --- | --- |
| `SITEMAP_ENABLED` | `true`. Off, `/sitemap.xml` and the screen answer `404`, and robots.txt no longer names the sitemap |
| `SITE_URL` | The address every entry starts with; falls back to `APP_URL` |
| `APP_LOCALES` | Each language version of a page is listed, pointing at the others with `hreflang` |

## For developers

The sitemap module gathers; other modules only describe their pages, through the kernel's `Module::public_pages` hook, and know nothing of sitemaps or search engines. From the contact module ([modules/contact/src/lib.rs](../../modules/contact/src/lib.rs)):

```rust
use cms_kernel::modules::{PublicPage, PublicPagesFuture};

fn public_pages(&self) -> PublicPagesFuture<'_> {
    Box::pin(async { Ok(vec![PublicPage::new("/contact", i18n::trans("Contact"), "Contact")]) })
}
```

`PublicPage::new(path, title, group)` takes the address on this site, the title staff see (translated) and the group, in English, that the screen lists it under and staff may leave out whole. Optional:

| Builder | Use |
| --- | --- |
| `.key("service:12")` | Names the page for good, so a choice about it outlives a new address. Defaults to the path. |
| `.updated_at(timestamp)` | Written as `<lastmod>` |
| `.languages(vec![(locale, path), …])` | Every language version, itself included, when there's more than one |

The hook is asked while the module runs, on the current site, whenever the sitemap or the screen is built. Leave out pages that need signing in, pages their authors keep from search engines, and addresses that only answer forms or scripts. The bookings module lists only services that take bookings ([modules/bookings/src/lib.rs](../../modules/bookings/src/lib.rs)); the pages module's answer is in [modules/pages/src/public_pages.rs](../../modules/pages/src/public_pages.rs). `cms_kernel::modules::public_pages::all()` gives every running module's pages, for any other module that wants the list.

The built sitemap is kept for up to 10 minutes, and built again at once when page content, the choices or the build (a deploy) change. The [response cache](response-cache.md) can keep `/sitemap.xml` too.

## Limits and gotchas

- One file of up to 50,000 addresses; a page in three languages counts three times. There's no sitemap index yet.
- Another module's new page, such as a new bookings service, shows within 10 minutes; pages content at once.
- A choice to leave a page out is kept while the page is unpublished, so it's still left out when published again.
- Every entry starts with `SITE_URL` (else `APP_URL`), as canonical links do, so on a site with several sites each sitemap uses that address too.
- robots.txt (the [seo](seo.md) module) disallows `/api`, so modules don't list API addresses.

## Upgrading

Before 2.2 the seo module served `/sitemap.xml`. `npm run cms:update` installs the sitemap module on a site that has seo, so the sitemap stays; nothing is left out until staff choose to.

## See also

- The sitemap rules in [Business rules](../business-rules.md#search-engines-and-old-links)
- [SEO](seo.md), [Modules → Rust half](../modules.md#the-rust-half)
- [modules/sitemap/src/sitemap.rs](../../modules/sitemap/src/sitemap.rs), [modules/sitemap/src/admin.rs](../../modules/sitemap/src/admin.rs), [modules/sitemap/src/choices.rs](../../modules/sitemap/src/choices.rs), [src/modules/public_pages.rs](../../src/modules/public_pages.rs)
