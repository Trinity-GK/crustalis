# Feeds

The `feeds` module serves Atom feeds, so readers can follow the site in a feed reader: `/feed.xml` for the whole site and `/tags/{slug}/feed.xml` for each tag.

## In the admin

Nothing to set up. Every published page and post is in the site feed, and in the feed of each of its tags ([Pages](pages.md) has tagging). Give readers the address, or link it from a menu with a **Link** of `/feed.xml` ([Menus](menus.md)).

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `FEEDS_ENABLED` | `true` | Serve the feeds and link them from every page's `<head>` |

Remove it with `npm run module:remove feeds`. It has no tables.

## For developers

```sh
curl https://example.com/feed.xml
curl https://example.com/tags/release-notes/feed.xml
```

Each feed has the 20 newest live items (pages, posts and other types) with their full, sanitized HTML, in the visitor's language where a translation exists. Feeds are built through the content cache, so any content change shows on the next request, and are sent with `Cache-Control: public, max-age=900`:

```rust
let xml = content_cache::remember(&format!("feed:{locale}"), async || {
    let site = settings::current().await?;
    let pages = home::latest(None, &locale, atom::ENTRIES).await?;
    laravel::Result::Ok(atom::atom(&site.site_name, "/feed.xml", "/", &pages))
})
.await?;
```

The module adds the site feed to every site page with the `head` hook, the smallest example of it:

```rust
fn head(&self, bundle: Bundle) -> &'static str {
    match bundle {
        Bundle::Site => r#"<link rel="alternate" type="application/atom+xml" href="/feed.xml">"#,
        Bundle::Admin => "",
    }
}
```

Tag pages also link their own feed; they learn the module is on from the `modules.feeds.enabled` prop.

## Limits and gotchas

- Drafts, scheduled and trashed items never appear. A tag with no live pages has no feed (`404`).
- Only the newest 20 entries; there is no paging.
- Entries carry the body's HTML from the same sanitizer as the page itself.
- There is no RSS 2.0 or JSON Feed, only Atom.

## See also

- [Content → Pages](../content.md#pages) and FEED rules in [Business rules](../business-rules.md#pages-content)
- [modules/feeds/src/lib.rs](../../modules/feeds/src/lib.rs), [modules/feeds/src/handlers.rs](../../modules/feeds/src/handlers.rs), [modules/feeds/src/atom.rs](../../modules/feeds/src/atom.rs)
