# Page cache

The public site caches what it builds from content: the home page list (per language), each live page's rendered body and language links, the blog list, menus, the sitemap and feeds. Every key carries a content version that any page or translation write bumps, so a publish shows on the very next request, and the build, so a deploy shows at once too. Nobody has to clear anything by hand.

## In the admin

There's nothing to press. Saving, publishing, unpublishing, trashing, translating or approving a page, editing a menu, or saving a crop marks the cache out of date. A scheduled page going live refreshes it within a minute (`pages:publish-scheduled`).

Staff previewing drafts at their public address always bypass the cache.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `CACHE_STORE` | `database` in `.env.example` | `database`, `redis` or `memory`. With more than one site container, use a shared store (`redis` or `database`), never `memory` |
| `REDIS_URL`, `REDIS_CACHE_DB` | | Redis or Valkey for `CACHE_STORE=redis` |
| `SCHEDULE_PUBLISH` | `* * * * *` | How often scheduled pages are checked |

In production the app logs a startup warning when `CACHE_STORE=memory`.

## For developers

Cache anything you build from content with `content_cache::remember(name, compute)`. The name is per site, per content version and per build, so you don't have to forget it yourself. Put the locale in the name when the result depends on it. From the blog's list ([modules/pages/src/site/posts.rs](../../modules/pages/src/site/posts.rs)):

```rust
use cms_kernel::support::content_cache;

let posts = content_cache::remember(&format!("posts:{locale}"), async || {
    laravel::Result::Ok(serde_json::to_value(home::latest_of(&POST, &locale, LISTED).await?)?)
})
.await?;
```

The value must serialize. Entries live 6 hours at most; a content change replaces them sooner.

If your code changes something cached pages show, without writing a page (a module's own data shown on every page, say), mark the cache out of date:

```rust
content_cache::changed().await?;
```

Page and translation writes already do this through the pages module's model listeners ([listeners.rs](../../modules/pages/src/listeners.rs)), and its `support::editing` does it for trashing.

Some changes aren't content writes: changing `IMAGE_PROVIDER` or `IMAGE_FORMATS` changes the image markup inside cached bodies. Clear the whole cache then:

```sh
cargo run -- cache:clear
```

## Limits and gotchas

- Only content is cached. Pages are still rendered per request, with the visitor's session, and sent as `private, no-cache`, so no CDN keeps them.
- Data a module's `page_section` returns isn't cached: it runs on every view.
- A version bump makes every cached entry for that site stale at once. Old entries simply age out.
- A deploy does the same for every site: the key carries the server binary's size and modification time (`support::builds`), so what the last build made, such as a sitemap built by older code, isn't served. Restarting the same build keeps the cache.
- Each site in a [multi-site](multi-site.md) installation has its own version, so one site's publish leaves the others' caches alone.

## See also

- [Content → Page cache](../content.md#page-cache), the PAGE-14 rule in [Business rules](../business-rules.md#pages-content), [Deployment → Scaling out](../deployment.md#scaling-out)
- [src/support/content_cache.rs](../../src/support/content_cache.rs)
