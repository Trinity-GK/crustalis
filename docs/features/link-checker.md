# Broken links

The `link_checker` module finds links in published pages that lead nowhere, or that moved, and lists them with the pages to fix. The check runs every day and whenever staff ask for one.

## In the admin

1. Open **Admin → Broken links**. The top line says how many links there are and when they were last checked.
2. Each link is marked **Broken** or **Moved**, with the pages that contain it. Open a page from the list, fix the link and save.
3. Press **Check now** to check again. The check is queued, and results appear as they come in. Starting a check is in the audit log.

While any link is broken, the **Overview** shows a card (":count broken links in published pages") with a **Show** button.

The screen is open to staff who can view pages (`pages.view`); the module adds no permission of its own.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `LINK_CHECKER_ENABLED` | `true` | Check links and serve **Admin → Broken links**. `false` hides the screen and the overview card, and stops the schedule |
| `SCHEDULE_LINKS` | `0 4 * * *` | When `links:check` runs (cron, UTC, or `off`) |
| `LINK_CHECK_CONCURRENCY` | `4` | Hosts checked at once |
| `LINK_CHECK_HOST_DELAY_MS` | `1000` | The pause between requests to one host |
| `LINK_CHECK_TIMEOUT_SECONDS` | `10` | Each request's time limit |
| `LINK_CHECK_IGNORE` | | Path prefixes on the site to skip, comma-separated |

Remove the module with `npm run module:remove link_checker`; its tables (`links`, `link_pages`) stay.

## For developers

Run a check by hand, or see when it's scheduled:

```sh
cargo run -- links:check
cargo run -- schedule:list
```

Links within the site are checked against what the CMS serves: live pages and translations, posts, tags and the fixed routes. A module's own routes aren't known to the checker, so list their prefixes to have links to them skipped rather than reported:

```ini
LINK_CHECK_IGNORE=/reviews,/shop
```

Links to other sites are requested with `HEAD`, then `GET` when `HEAD` is refused, under a user agent naming the site. Redirects are followed one hop at a time, five at most.

**AI assistant tool** ([mcp](mcp.md)): `broken_links_list`, which reads the broken and moved links (needs `pages.view`).

## Limits and gotchas

- Drafts aren't checked. Anchors, `mailto:` and `tel:` links and files are left alone.
- An old address that redirects to a live page counts as moved, not broken.
- No request goes to a private, loopback or link-local address, or to a name without a public address, even after a redirect.
- Links no live page uses any more are forgotten.
- **Check now** is limited to twice a minute, and runs on the queue: without a worker nothing happens.

## See also

- [Content → Broken links](../content.md#broken-links), LINKS rules in [Business rules](../business-rules.md#broken-links)
- [modules/link_checker/src/checker.rs](../../modules/link_checker/src/checker.rs), [modules/link_checker/src/lib.rs](../../modules/link_checker/src/lib.rs)
