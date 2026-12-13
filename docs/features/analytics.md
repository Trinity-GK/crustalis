# Analytics

The `analytics` module counts page views on the public site itself and shows them on the admin overview: where visitors came from, their countries, the campaigns that brought them, the goals they reached and how fast pages felt. It uses no cookies or third parties and stores nothing personal, so it needs no consent banner.

## In the admin

**Read the numbers.** Open **Admin → Overview**. The **Site visits** card shows:

- **Views** and **Visitors** over 7 and 30 days
- **Top pages** and **Top referrers**
- **Countries**: where views came from
- **Campaigns**: views from links with `utm_source`, `utm_medium` or `utm_campaign`, such as `https://example.com/?utm_source=newsletter&utm_campaign=spring`
- **Goals**: how many visitors reached each, and what share of all visitors that is
- **Slowest pages**: the pages with the slowest **LCP**, with their **INP** and **CLS** (see [Web Vitals](#web-vitals)). Green is good, amber needs work, red is poor.

You need the **View site analytics** permission (`analytics.view`); grant it in **Admin → Roles**.

**Set goals.** Open **Admin → System → Goals** (permission **Manage analytics goals**, `analytics.goals`). Under **Add a goal**, enter a **Name**, choose when it **Counts when**, and fill in the last field:

| Counts when | Enter | Example |
| --- | --- | --- |
| **A page is reached** | The page's path | `/contact/thanks` |
| **A link or button is clicked** | The link's address, or a name you gave it with `data-goal` | `/pricing`, `https://shop.example.com`, `booked` |
| **A form is sent** | The form's slug, from its address | `contact` for `/forms/contact` |

Press **Add goal**. It counts from then on. The list shows each goal's numbers over 30 days; the bin icon removes a goal with what it counted.

To name a link in a page, write it as HTML in the page body: `<a href="/book" data-goal="booked">Book a table</a>`. A goal can also be an [experiment's](feature-flags.md) goal.

**Pause counting.** Open **Admin → Settings**, choose **Analytics** under **Module settings**, untick **Count page views** and press **Save settings**. Tick it again to resume. This pauses goals and Web Vitals too, and needs `settings.manage`.

## Countries

Each view keeps the visitor's country as two letters, looked up in a database on the server. The address itself is never kept or sent anywhere.

The database comes from [DB-IP](https://db-ip.com) (its free country database, under CC BY 4.0), which needs no account. The overview credits it, as its licence asks. To use MaxMind's GeoLite2 instead, make a free account at maxmind.com, create a licence key, and set `ANALYTICS_MAXMIND_ACCOUNT_ID` and `ANALYTICS_MAXMIND_LICENSE_KEY`.

`analytics:geoip` fetches the database. It runs every day and fetches only when the copy is missing or a month old. After installing, run it once rather than wait:

```sh
laravel analytics:geoip           # or cargo run -- analytics:geoip; --force fetches even a current copy
```

Until the database is there, `laravel doctor` and **Admin → System** show a warning and views have no country. Each server process picks up a new copy within five minutes.

## Web Vitals

Visitors' browsers measure three [Core Web Vitals](https://web.dev/articles/vitals) and send them when the visitor leaves the page:

- **LCP**: how long the largest part of the page took to show. Good is up to 2.5 s, poor is over 4 s.
- **INP**: how quickly the page answered clicks and keys. Good is up to 200 ms, poor is over 500 ms.
- **CLS**: how much the page jumped around while loading. Good is up to 0.1, poor is over 0.25.

Each day the module keeps the 75th percentile per page: three in four visits were that fast or faster, which is how Google judges a page. The overview combines the days, weighted by how many visits each measured.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `ANALYTICS_ENABLED` | `true` | Switch the module off |
| `ANALYTICS_BATCH_SIZE` | `25` | Page views kept in memory before they're written together; `1` writes each at once |
| `ANALYTICS_FLUSH_SECONDS` | `10` | The longest a view waits in memory before it's written |
| `SCHEDULE_ANALYTICS` | `*/10 * * * *` | When `analytics:aggregate` rolls raw rows into daily totals (cron, UTC, or `off`) |
| `ANALYTICS_COUNTRIES` | `true` | Keep each view's country |
| `ANALYTICS_GEOIP_DATABASE` | `storage/app/geoip/country.mmdb` | Where the country database is kept |
| `ANALYTICS_MAXMIND_ACCOUNT_ID`, `ANALYTICS_MAXMIND_LICENSE_KEY` | empty | Use MaxMind's GeoLite2 instead of DB-IP |
| `SCHEDULE_ANALYTICS_GEOIP` | `23 4 * * *` | When `analytics:geoip` checks the country database (cron, UTC, or `off`) |
| `ANALYTICS_WEB_VITALS` | `true` | Visitors' browsers report Web Vitals |
| **Count page views** (Admin → Settings → Analytics) | on | Staff can pause counting without a deploy |

Remove it with `npm run module:remove analytics`. Its tables stay: `page_views`, `page_view_days`, `page_view_totals`, `page_view_referrers`, `page_view_countries`, `page_view_campaigns`, `analytics_goals`, `analytics_goal_hits`, `analytics_goal_totals`, `web_vitals` and `web_vital_totals`.

## For developers

Views are counted by the module's `web_middleware` (`page_views::count_page_views`), which wraps every site request. Goals and Web Vitals come from the site's script (`modules/analytics/resources/js/site/FooterItem.vue`), which posts them with `navigator.sendBeacon` to `POST /analytics/goals` and `POST /analytics/vitals`. Both answer `204` whether or not they counted. The scheduler rolls everything up:

```sh
cargo run -- analytics:aggregate   # daily totals; deletes raw rows from before yesterday
```

The same figures are available in Rust, for any number of days:

```rust
use app::modules::analytics::{goals, page_views, vitals}; // `crate::…` inside the module

let totals = page_views::totals(30).await?;          // views and visitors
let pages = page_views::top_pages(30, 10).await?;
let referrers = page_views::top_referrers(30, 10).await?;
let countries = page_views::top_countries(30, 10).await?;
let campaigns = page_views::top_campaigns(30, 10).await?;
let goals = goals::results(30).await?;               // each goal with its conversions and visitors
let slow = vitals::slowest(30, 5).await?;            // 75th-percentile LCP, INP and CLS per page
```

**Report a goal from your own code.** Clicks on links and on anything with `data-goal` are reported by themselves. For anything else, such as a booking finished in a Vue component, call `reach` with the goal's name, and add a goal for it under **A link or button is clicked**:

```ts
import { reach } from '@/shared/goals';

reach('booked');           // a name
reach(`form:${slug}`);     // what the forms module reports when a form is sent
```

`onGoal(listener)` in the same file hears every goal reached; the experiments in `feature_flags` use it.

AI assistants get one tool, `analytics_summary` (needs `analytics.view`), with optional `days` (1–365, 30 by default) and `limit`. It returns the totals, top pages and referrers, countries, campaigns, goals and slowest pages. In a test:

```rust
let analyst = app::testing::staff_with(&["admin.access", "analytics.view"]).await?;
let month = app::tools::call(&analyst, &laravel::config(), false, "analytics_summary", json!({}))
    .await
    .unwrap();
assert_eq!(month["days"], 30);
```

Set `ANALYTICS_BATCH_SIZE=1` in a test application so each view is written right away, and point `ANALYTICS_GEOIP_DATABASE` at a test database, as the module's own tests do (`modules/analytics/tests/mod.rs` builds a tiny one).

## Limits and gotchas

- A visitor is a SHA-256 hash of the IP address, browser string and site under a salt that changes each day, so the same person counts once a day, however many pages they read. "Visitors" over 7 or 30 days are those daily counts added up. Goals count visitors the same way. Days rolled up before this was so (before the countries and goals came) counted someone once per page they read.
- Only the referring site's host is kept, never the full URL. A campaign is counted on the page the link opened, not on the pages after it.
- Not counted: the admin, account and sign-in screens, feeds, files, errors, prefetches, bots, and signed-in staff who can open the admin. The same goes for goals and Web Vitals.
- Countries are as good as the database: an address from a VPN or a company network may show the wrong country, and private addresses show none.
- LCP is measured for the page a visitor opened. INP and CLS go on across the pages they then open within the site, and count for that first page.
- A page goal counts views of that page, so it shows views rather than separate reaches. A click goal counts each click once per page shown.
- The overview reads the rolled-up totals, so it lags by up to one `analytics:aggregate` run plus one batch.
- A restart loses at most one unwritten batch per process. Totals are kept until you delete them.

## See also

- [Operations → Analytics](../operations.md#analytics) for exactly what is stored
- [Feature flags and experiments](feature-flags.md), which use the same goals
- [modules/analytics/src/lib.rs](../../modules/analytics/src/lib.rs), [page_views.rs](../../modules/analytics/src/page_views.rs), [countries.rs](../../modules/analytics/src/countries.rs), [goals.rs](../../modules/analytics/src/goals.rs), [vitals.rs](../../modules/analytics/src/vitals.rs), [tools.rs](../../modules/analytics/src/tools.rs)
