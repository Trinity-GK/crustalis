# Redirects and the 404 log

The `redirects` module adds redirects staff make by hand, for addresses the automatic ones don't cover: a removed page, a short link, an old site's paths. It also counts the public addresses that answered "not found", so staff can see what visitors are missing and turn those into redirects.

Renamed pages need nothing from this module: their old addresses redirect by themselves ([SEO and sitemaps](seo.md#old-addresses)).

## In the admin

**Add a redirect**

1. Open **Admin → Redirects** and press **New redirect**.
2. **From**: a path on this site, such as `/summer-sale`.
3. **To**: a path on this site, or the full address of another site.
4. **Type**: **Permanent (301)** or **Temporary (302)**.
5. Add a **Note** if it helps, and press **Save redirect**.

The list shows each redirect's **Hits**, 50 to a page; **Search addresses** finds one by either address. **Edit** changes one; removing one makes the address a `404` again. Below the list, **Renamed pages** shows the automatic old addresses of pages, read-only.

**Use the 404 log**

1. Open **Admin → 404 log**. It lists each **Path** that answered "not found", with a **Count** and when it was **Last seen**, the most requested first.
2. Press **Create redirect** on a path: the redirect form opens with **From** filled in. Saving it clears the path from the log and takes you back to the log for the next one.
3. Or press **Dismiss** to remove a path you don't care about.

Adding, changing and removing redirects is in the audit log.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `REDIRECTS_ENABLED` | `true` | Apply redirects, count 404s, and serve both screens. `false` leaves a 404 a 404, uncounted |
| `SCHEDULE_PRUNE` | `0 3 * * *` | `redirects:prune` runs with the core's pruning |

Permission: `redirects.manage` ("Manage redirects and the 404 log"). Remove the module with `npm run module:remove redirects`; its tables (`redirects`, `not_found_paths`) stay.

## For developers

The module works through the `web_middleware` hook: it runs after everything else and only looks at public `GET` and `HEAD` requests that answered `404` ([not_found.rs](../../modules/redirects/src/not_found.rs)). So a live page always wins over a redirect, and ordinary page views cost no lookup. It is the reference example of `web_middleware`:

```rust
fn web_middleware(&self) -> MiddlewareGroup {
    MiddlewareGroup::new().with(not_found::redirect_or_log_not_found)
}
```

Prune old 404s by hand:

```sh
cargo run -- redirects:prune
```

**AI assistant tools** ([mcp](mcp.md)), all needing `redirects.manage`: `redirects_list` and `redirects_not_found` read; `redirects_create` writes; `redirects_delete` removes.

## Limits and gotchas

- A redirect can't start at the admin, sign-in, account or system paths, point at itself, or form a chain or loop.
- Paths are matched without their query string or trailing slash.
- The 404 log keeps the path only: no address, browser or referrer. Bots and the admin aren't logged, at most 5,000 paths are kept, and paths not seen for 30 days are pruned.
- Only `http(s)` targets are accepted for other sites.

## See also

- [Content → Redirects and the 404 log](../content.md#redirects-and-the-404-log), REDIR rules in [Business rules](../business-rules.md#redirects-and-the-404-log), [Import](import.md) (redirects for imported content)
- [modules/redirects/src/not_found.rs](../../modules/redirects/src/not_found.rs), [modules/redirects/src/admin](../../modules/redirects/src/admin)
