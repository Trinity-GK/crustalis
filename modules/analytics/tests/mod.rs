//! Page-view analytics: what counts, what's never stored, and how views roll up for the overview.

use app::models::User;
#[cfg(module = "pages")]
use cms_module_pages::models::Page;
use app::modules::analytics::page_views as analytics;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

const BROWSER: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";
const OTHER_BROWSER: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) Gecko/20100101 Firefox/133.0";

/// Each view is written as it happens, so tests see it right away.
fn counted() -> Application {
    app::testing::configure().with_env("ANALYTICS_BATCH_SIZE", "1").create()
}

#[derive(db::FromRow, Debug)]
struct RawView {
    day: String,
    path: String,
    referrer: Option<String>,
    visitor: String,
}

async fn raw_views() -> laravel::Result<Vec<RawView>> {
    db::table("page_views")
        .select(["day", "path", "referrer", "visitor"])
        .order_by("id")
        .get()
        .await
}

#[cfg(module = "pages")]
async fn published_page() -> laravel::Result<Page> {
    create!(Page::factory().published() { title: "Hello", slug: "hello" }).await
}

#[cfg(module = "pages")]
#[laravel::test(app = counted)]
async fn analytics_1_a_page_view_is_counted_with_the_referring_site(app: Application) -> laravel::Result<()> {
    published_page().await?;

    app.get("/pages/hello")
        .header("user-agent", BROWSER)
        .header("referer", "https://www.news.example.org/story?id=7&utm_source=secret")
        .header("host", "cms.test")
        .await
        .assert_ok();
    // A link inside the site isn't a referrer.
    app.get("/pages/hello")
        .header("user-agent", BROWSER)
        .header("referer", "http://cms.test/")
        .header("host", "cms.test")
        .await
        .assert_ok();

    let views = raw_views().await?;
    assert_eq!(views.len(), 2);
    assert_eq!(views[0].path, "/pages/hello");
    assert_eq!(views[0].day, laravel::now().format("%Y-%m-%d").to_string());
    assert_eq!(views[0].referrer.as_deref(), Some("news.example.org"));
    assert_eq!(views[1].referrer, None);

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test(app = counted)]
async fn analytics_2_no_address_or_browser_is_stored(app: Application) -> laravel::Result<()> {
    published_page().await?;

    app.get("/pages/hello")
        .header("user-agent", BROWSER)
        .with_ip([203, 0, 113, 7])
        .await
        .assert_ok();
    app.get("/pages/hello")
        .header("user-agent", BROWSER)
        .with_ip([203, 0, 113, 7])
        .await
        .assert_ok();
    app.get("/pages/hello")
        .header("user-agent", OTHER_BROWSER)
        .with_ip([198, 51, 100, 9])
        .await
        .assert_ok();

    let views = raw_views().await?;
    assert_eq!(views.len(), 3);
    // The same visitor gets the same hash that day; someone else gets another.
    assert_eq!(views[0].visitor, views[1].visitor);
    assert_ne!(views[0].visitor, views[2].visitor);
    assert_eq!(views[0].visitor.len(), 16);

    // Neither the address nor the browser string appears anywhere in the table.
    let everything: Vec<(i64, String, String, Option<String>, String)> = db::table("page_views")
        .select(["id", "day", "path", "referrer", "visitor"])
        .get()
        .await?;
    let dump = format!("{everything:?}");
    for personal in ["203.0.113.7", "198.51.100.9", "Chrome", "Firefox", "Mozilla"] {
        assert!(!dump.contains(personal), "{personal} was stored");
    }

    // No cookie is set for counting.
    let response = app.get("/pages/hello").header("user-agent", BROWSER).await;
    let cookies: Vec<_> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter(|value| {
            value.to_ascii_lowercase().contains("analytic") || value.to_ascii_lowercase().contains("visitor")
        })
        .collect();
    assert!(cookies.is_empty());

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test(app = counted)]
async fn analytics_3_bots_staff_and_non_pages_are_skipped(app: Application) -> laravel::Result<()> {
    published_page().await?;
    let admin = User::factory().admin().with_two_factor().create().await?;
    let member = User::factory().create().await?;

    app.get("/pages/hello")
        .header(
            "user-agent",
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
        )
        .await
        .assert_ok();
    app.get("/pages/hello")
        .header("user-agent", "curl/8.4.0")
        .await
        .assert_ok();
    app.get("/pages/hello").await.assert_ok();
    app.get("/pages/hello")
        .header("user-agent", BROWSER)
        .acting_as(&admin)
        .await
        .assert_ok();
    app.get("/feed.xml").header("user-agent", BROWSER).await.assert_ok();
    app.get("/sitemap.xml").header("user-agent", BROWSER).await.assert_ok();
    app.get("/pages/missing")
        .header("user-agent", BROWSER)
        .await
        .assert_not_found();
    app.get("/pages/hello")
        .header("user-agent", BROWSER)
        .header("sec-purpose", "prefetch")
        .await
        .assert_ok();
    app.get("/admin")
        .header("user-agent", BROWSER)
        .acting_as(&admin)
        .await
        .assert_ok();
    app.assert_database_count("page_views", 0).await;

    // A signed-in member is a visitor like any other.
    app.get("/pages/hello")
        .header("user-agent", BROWSER)
        .acting_as(&member)
        .await
        .assert_ok();
    app.assert_database_count("page_views", 1).await;

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test(app = counted)]
async fn analytics_4_switching_it_off_in_settings_stops_counting(app: Application) -> laravel::Result<()> {
    published_page().await?;
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.put("/admin/settings/modules/analytics")
        .acting_as(&admin)
        .json(json!({ "values": { "count": false } }))
        .await
        .assert_redirect();
    assert!(!app::modules::analytics::counting().await?);

    app.get("/pages/hello").header("user-agent", BROWSER).await.assert_ok();
    app.assert_database_count("page_views", 0).await;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("cards.analytics");

    Ok(())
}

async fn raw(day: &str, path: &str, referrer: Option<&str>, visitor: &str) -> laravel::Result<()> {
    db::table("page_views")
        .insert(values! {
            day: day,
            path: path,
            referrer: referrer,
            visitor: visitor,
            created_at: laravel::now().timestamp(),
        })
        .await?;

    Ok(())
}

fn day(days_ago: i64) -> String {
    laravel::now().minus(days_ago.days()).format("%Y-%m-%d").to_string()
}

#[laravel::test]
async fn analytics_5_the_scheduled_task_rolls_up_and_prunes(app: Application) -> laravel::Result<()> {
    let (today, yesterday, older) = (day(0), day(1), day(3));

    raw(&today, "/", Some("search.example"), "aaaa").await?;
    raw(&today, "/", None, "aaaa").await?;
    raw(&today, "/", None, "bbbb").await?;
    raw(&today, "/pages/hello", Some("search.example"), "aaaa").await?;
    raw(&yesterday, "/", None, "cccc").await?;
    raw(&older, "/blog", Some("social.example"), "dddd").await?;

    let pruned = analytics::aggregate().await?;
    assert_eq!(pruned, 1);

    app.assert_database_has(
        "page_view_totals",
        json!({ "day": today, "path": "/", "views": 3, "visitors": 2 }),
    )
    .await;
    app.assert_database_has(
        "page_view_totals",
        json!({ "day": today, "path": "/pages/hello", "views": 1, "visitors": 1 }),
    )
    .await;
    app.assert_database_has("page_view_totals", json!({ "day": older, "path": "/blog", "views": 1 }))
        .await;
    app.assert_database_has(
        "page_view_referrers",
        json!({ "day": today, "host": "search.example", "views": 2 }),
    )
    .await;
    // Raw rows before yesterday are gone; their totals stay.
    app.assert_database_count("page_views", 5).await;

    // Running again recounts a day rather than adding to it.
    raw(&today, "/", None, "eeee").await?;
    analytics::aggregate().await?;
    app.assert_database_has(
        "page_view_totals",
        json!({ "day": today, "path": "/", "views": 4, "visitors": 3 }),
    )
    .await;
    app.assert_database_count("page_view_totals", 4).await;

    Ok(())
}

#[laravel::test]
async fn analytics_6_the_overview_shows_totals_to_those_allowed(app: Application) -> laravel::Result<()> {
    raw(&day(0), "/", Some("search.example"), "aaaa").await?;
    raw(&day(0), "/", None, "bbbb").await?;
    raw(&day(0), "/pages/hello", None, "aaaa").await?;
    raw(&day(10), "/blog", Some("social.example"), "cccc").await?;
    raw(&day(40), "/ancient", None, "dddd").await?;
    analytics::aggregate().await?;

    let analyst = app::testing::staff_with(&["admin.access", "analytics.view"]).await?;
    let editor = app::testing::staff_with(&["admin.access", "pages.view"]).await?;

    app.get("/admin")
        .acting_as(&analyst)
        .await
        .assert_inertia()
        .equals("cards.analytics.last7.views", 3)
        .equals("cards.analytics.last7.visitors", 3)
        .equals("cards.analytics.last30.views", 4)
        .equals("cards.analytics.topPages.0.path", "/")
        .equals("cards.analytics.topPages.0.views", 2)
        .equals("cards.analytics.topPages.0.visitors", 2)
        .equals("cards.analytics.topReferrers.0.host", "search.example")
        .missing("cards.analytics.topPages.3");

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .missing("cards.analytics");

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test]
async fn analytics_7_views_are_batched_until_flushed(app: Application) -> laravel::Result<()> {
    published_page().await?;

    app.get("/pages/hello").header("user-agent", BROWSER).await.assert_ok();
    app.assert_database_count("page_views", 0).await;

    analytics::flush().await?;
    app.assert_database_count("page_views", 1).await;

    Ok(())
}

#[laravel::test]
async fn analytics_8_views_roll_up_on_a_schedule(app: Application) {
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_contains("analytics:aggregate");
}

fn switched_off() -> Application {
    app::testing::with_module("analytics", false)
        .with_env("ANALYTICS_BATCH_SIZE", "1")
        .create()
}

#[cfg(module = "pages")]
#[laravel::test(app = switched_off)]
async fn analytics_9_switched_off_nothing_is_counted_or_shown(app: Application) -> laravel::Result<()> {
    published_page().await?;
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/pages/hello").header("user-agent", BROWSER).await.assert_ok();
    app.assert_database_count("page_views", 0).await;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("cards.analytics");
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_missing("analytics:aggregate");

    Ok(())
}

#[laravel::test]
async fn analytics_tools_summarize_any_number_of_days(_app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    raw(&day(0), "/", Some("search.example"), "aaaa").await?;
    raw(&day(0), "/pages/hello", None, "bbbb").await?;
    raw(&day(0), "/pages/hello", None, "cccc").await?;
    raw(&day(40), "/ancient", None, "dddd").await?;
    analytics::aggregate().await?;

    let editor = app::testing::staff_with(&["admin.access", "pages.view"]).await?;
    assert!(
        app::tools::call(&editor, &config, false, "analytics_summary", json!({}))
            .await
            .is_err()
    );

    let analyst = app::testing::staff_with(&["admin.access", "analytics.view"]).await?;
    let month = app::tools::call(&analyst, &config, false, "analytics_summary", json!({}))
        .await
        .unwrap();
    assert_eq!((month["days"].clone(), month["totals"]["views"].clone()), (json!(30), json!(3)));
    assert_eq!(month["top_pages"][0]["path"], "/pages/hello");
    assert_eq!(month["top_referrers"][0]["host"], "search.example");

    let longer = app::tools::call(&analyst, &config, false, "analytics_summary", json!({ "days": 60, "limit": 1 }))
        .await
        .unwrap();
    assert_eq!(longer["totals"]["views"], 4);
    assert_eq!(longer["top_pages"].as_array().map(Vec::len), Some(1));

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test(app = counted)]
async fn analytics_9_each_site_counts_its_own_views(app: Application) -> laravel::Result<()> {
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    published_page().await?;
    create!(Page::factory().published() { title: "Shop", slug: "shop-hello", site_id: shop.id }).await?;

    app.get("/pages/shop-hello")
        .header("user-agent", BROWSER)
        .header("host", "shop.test")
        .await
        .assert_ok();
    app.get("/pages/hello").header("user-agent", BROWSER).await.assert_ok();
    analytics::aggregate().await?;

    let sites: Vec<i64> = db::table("page_view_totals").order_by("site_id").pluck("site_id").await?;
    assert_eq!(sites, [1, shop.id as i64]);
    // Outside a request: the default site's numbers only.
    let top = analytics::top_pages(30, 10).await?;
    assert_eq!(top.len(), 1);
    assert_eq!(top[0].path, "/pages/hello");

    Ok(())
}