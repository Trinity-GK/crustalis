# Response cache

The `response_cache` module keeps whole pages, ready to send, for visitors who aren't signed in. The first visit builds a page as usual and keeps it; later visits get the kept copy without running the handler, the database queries or server-side rendering. A page stays cached until any data it may show changes: a save in the admin, a comment, a new sign-up for an event, a scheduled post going live. Then every cached page is out of date at once, and each is built again on its next visit.

Staff choose which pages are cached. Nothing is cached until they turn it on.

## In the admin

Open **Admin → Settings → Response cache** (staff with `response_cache.manage`; admins hold it).

1. Turn on **Cache pages for visitors**.
2. Under **Pages to cache**, tick the routes to cache. Modules offer the routes of pages that show only stored content: pages and posts, the home page, tag pages and content types (`pages`), the feeds (`feeds`), the sitemap and `robots.txt` (`seo`).
3. **Other routes** takes any other public route, one per line, as it's registered: `/events`, `/products/{slug}`. Only add pages that look the same to every visitor and change only when stored data does.
4. **Longest time cached** (1 minute to a week; a day by default): a page is built again after this even when nothing changed, for pages that also depend on the time, such as a list of upcoming events.
5. **Most pages kept** (10 to 100,000; 5,000 by default): once a version of the data has this many cached pages, further pages are built for each visit until the next change, so made-up addresses can't fill the cache.
6. **Query parameters allowed** (`page` by default): an address with any other parameter, such as a tracking code (`?utm_source=…`) or a preview link, is never cached. Each allowed value gets its own copy.

Press **Save**. Saving empties the cache, so the new rules apply at once. **Empty the cache** builds every page of this site afresh on its next visit, which is only needed after a change the cache can't see (see below).

The cards above the form count, for this site, how many visits were answered from the cache, how many pages were built and kept, and the last change that emptied it (a table, or the database's structure). Every server counts (on a split deployment, the admin service shows what the site's servers served), adding its counts to the cache store every 10 seconds at most, so the last few seconds may not show yet.

Each response from a cached route says how the cache answered in its `X-Response-Cache` header: `hit` or `miss`. A response without the header wasn't cached at all.

## What is never cached

- Anything but a `GET` request, and the admin panel.
- Visitors who are signed in: staff see drafts and their own toolbar, and members their own name.
- A page shown right after a form, with a message (`Saved.`) or validation errors from the previous request.
- An address with a query parameter that isn't allowed, or over 512 characters.
- A response that isn't `200 OK`, sets a cookie, is marked `private` or `no-store` by its handler, has no content type, is streamed, or is over 2 MB.

Inertia visits (the JSON a page sends when someone follows a link) and partial reloads are kept apart from full pages. So are languages, and the address the site was reached at (scheme, host and port, as your trusted proxies report them), so a request with a forged `Host` header can't put its links into everyone's page. Each page carries the script nonce of the request it's sent for, so the content security policy holds for cached pages too.

Visitors who see different feature flags or are in different experiment groups get their own copies (the `feature_flags` module says what makes them differ).

## When the cache empties

Every successful write to a table a page may show empties the cache of every site, once the transaction it's in commits; a write that rolls back empties nothing. The server that made the change counts it before it answers, so the page after a save is always the new one. Changes from queue workers, the scheduler and console commands count as soon as they commit. A process that changes the database's structure is running migrations, so its changes count at its next request instead, and the cache never writes while a migration's transaction is open; new migrations come with a new build, whose pages are kept apart anyway.

Writes to tables no page shows don't empty it: sessions, the cache itself, queued jobs, the audit log, and the tables modules fill while people browse, such as page views, the 404 log, CSP reports and consent records. Each module lists its own.

A site's content version empties only that site's pages: the pages module moves it when a scheduled page goes live, which isn't a write.

The cache can't see changes made outside the application: SQL run by hand, another program writing to the database, or files edited on disk. Press **Empty the cache** after one, or run `laravel cache:clear`. A deploy needs neither: pages from the old build are never served by the new one.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `RESPONSE_CACHE_ENABLED` | `true` | Serve the chosen pages from the cache and serve the screen. `false` caches nothing |

Permission: `response_cache.manage` ("Manage the response cache"). The rules are site settings (`response_cache.*` in `settings`), so each site has its own. Remove the module with `npm run module:remove response_cache`; it has no tables.

Pages are kept in the cache store. With more than one server, or a queue worker beside the web server, use a shared store (`CACHE_STORE=redis` or `database`): with `memory`, each process keeps its own pages and never hears of another's changes. The module warns at startup, in `doctor` and on Admin → System when the store is private to the process.

## For developers

The module hooks into three places ([lib.rs](../../modules/response_cache/src/lib.rs)):

- **`page_middleware`** ([serve.rs](../../modules/response_cache/src/serve.rs)) runs inside the web middleware, after the site, the visitor and the locale are known, and around Inertia's rendering, so it keeps the finished HTML or JSON. A page's key holds the site, the language, the path and query, the request's Inertia headers, the build (the binary's and the Vite manifest's size and time) and the visitor's variant; its prefix holds the data version and the site's content version.
- **`db::listen`** ([changes.rs](../../modules/response_cache/src/changes.rs)), registered when the application boots, reads the table each write names (`INSERT INTO`, `UPDATE`, `DELETE FROM`, `REPLACE`, `TRUNCATE`, and a write after `WITH`). Schema changes and statements it can't read count as a change to everything. `db::after_commit` holds a write inside a transaction until it commits.
- **`content_cache::changed()`** moves the site's content version, which is part of every key.

Other modules take part through three `Module` hooks:

```rust
impl Module for Reviews {
    /// Routes whose pages show only stored data, offered under Pages to cache.
    fn cacheable_routes(&self) -> Vec<String> {
        vec!["/reviews".to_owned(), "/reviews/{slug}".to_owned()]
    }

    /// Tables written while serving visitors that no page shows.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["review_views"]
    }

    /// What makes this visitor's pages differ from another guest's; a copy is kept per value.
    fn page_variant(&self) -> VariantFuture<'_> {
        Box::pin(async { Ok(None) })
    }
}
```

A cached page is sent before the route's own middleware and Inertia's run, so middleware that must run on every visit belongs in `web_middleware` (as the analytics count and the rate limits do), not on a route that may be cached.

Leave a table out of `traffic_tables` whenever a page shows its rows: a table listed there by mistake leaves cached pages stale until their lifetime ends. A page that shows something about the visitor beyond what's listed under *What is never cached* (a cookie the handler reads, their IP address) must either say so with `page_variant` or not be offered.

Tests: `modules/response_cache/tests` (CACHE-1 to CACHE-15 in [the business rules](../business-rules.md#response-cache)), and the SQL reading in `changes.rs`.
