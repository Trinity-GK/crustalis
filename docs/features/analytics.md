# Analytics

The `analytics` module counts page views on the public site itself and shows them on the admin overview. It uses no cookies, scripts or third parties, and stores nothing personal, so it needs no consent banner.

## In the admin

**Read the numbers.** Open **Admin → Overview**. The **Site visits** card shows **Views, 7 days**, **Views, 30 days**, **Visitors, 7 days**, **Visitors, 30 days**, **Top pages (30 days)** and **Top referrers (30 days)**. You need the **View site analytics** permission (`analytics.view`); grant it in **Admin → Roles**.

**Pause counting.** Open **Admin → Settings**, choose **Analytics** under **Module settings**, untick **Count page views** and press **Save settings**. Tick it again to resume. This needs `settings.manage`.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `ANALYTICS_ENABLED` | `true` | Switch the module off |
| `ANALYTICS_BATCH_SIZE` | `25` | Page views kept in memory before they're written together; `1` writes each at once |
| `ANALYTICS_FLUSH_SECONDS` | `10` | The longest a view waits in memory before it's written |
| `SCHEDULE_ANALYTICS` | `*/10 * * * *` | When `analytics:aggregate` rolls raw views into daily totals (cron, UTC, or `off`) |
| **Count page views** (Admin → Settings → Analytics) | on | Staff can pause counting without a deploy |

Remove it with `npm run module:remove analytics`. Its tables (`page_views`, `page_view_totals`, `page_view_referrers`) stay.

## For developers

Views are counted by the module's `web_middleware` (`page_views::count_page_views`), which wraps every site request. The scheduler rolls them up:

```sh
cargo run -- analytics:aggregate   # daily totals per path and referrer; deletes raw views from before yesterday
```

The same figures are available in Rust, for any number of days:

```rust
use app::modules::analytics::page_views; // `crate::page_views` inside the module

let totals = page_views::totals(30).await?;          // views and visitors
let pages = page_views::top_pages(30, 10).await?;
let referrers = page_views::top_referrers(30, 10).await?;
```

AI assistants get one tool, `analytics_summary` (needs `analytics.view`), with optional `days` (1–365, 30 by default) and `limit`. In a test:

```rust
let analyst = app::testing::staff_with(&["admin.access", "analytics.view"]).await?;
let month = app::tools::call(&analyst, &laravel::config(), false, "analytics_summary", json!({}))
    .await
    .unwrap();
assert_eq!(month["days"], 30);
```

Set `ANALYTICS_BATCH_SIZE=1` in a test application so each view is written right away, as the module's own tests do.

## Limits and gotchas

- A visitor is a SHA-256 hash of the IP address, browser string and site under a salt that changes each day, so the same person counts once a day. "Visitors" over 7 or 30 days are those daily counts added up.
- Only the referring site's host is kept, never the full URL.
- Not counted: the admin, account and sign-in screens, feeds, files, errors, prefetches, bots, and signed-in staff who can open the admin.
- The overview reads the rolled-up totals, so it lags by up to one `analytics:aggregate` run plus one batch.
- A restart loses at most one unwritten batch per process. Totals are kept until you delete them.

## See also

- [Operations → Analytics](../operations.md#analytics) for exactly what is stored
- [modules/analytics/src/lib.rs](../../modules/analytics/src/lib.rs), [modules/analytics/src/page_views.rs](../../modules/analytics/src/page_views.rs), [modules/analytics/src/tools.rs](../../modules/analytics/src/tools.rs)
