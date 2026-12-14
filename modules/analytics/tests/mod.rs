//! Page-view analytics: what counts, what's never stored, and how views roll up for the overview.

use app::models::User;
#[cfg(module = "pages")]
use cms_module_pages::models::Page;
use app::modules::analytics::page_views as analytics;
use laravel::db::{self, values};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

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
        // aaaa read two pages that day and counts once.
        .equals("cards.analytics.last7.visitors", 2)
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
// Countries, campaigns, goals and Web Vitals.

/// A tiny IPv4 country database in the MaxMind format: addresses below 128.0.0.0 are in the
/// Netherlands, the rest in Japan.
fn country_database() -> Vec<u8> {
    fn string(text: &str) -> Vec<u8> {
        let mut bytes = vec![0x40 | text.len() as u8];
        bytes.extend(text.as_bytes());
        bytes
    }
    fn uint(control: u8, value: u64, size: usize) -> Vec<u8> {
        let mut bytes = vec![control | size as u8];
        bytes.extend(&value.to_be_bytes()[8 - size..]);
        bytes
    }
    fn country(code: &str) -> Vec<u8> {
        [vec![0xE1], string("country"), vec![0xE1], string("iso_code"), string(code)].concat()
    }

    let (nl, jp) = (country("NL"), country("JP"));
    // One node: the address's first bit picks a record, which points past the tree into the data.
    let record = |offset: usize| (1 + 16 + offset as u32).to_be_bytes()[1..].to_vec();
    let mut bytes = [record(0), record(nl.len()), vec![0; 16], nl, jp].concat();

    bytes.extend(b"\xAB\xCD\xEFMaxMind.com");
    bytes.push(0xE9);
    for (key, value) in [
        ("binary_format_major_version", uint(0xA0, 2, 2)),
        ("binary_format_minor_version", uint(0xA0, 0, 2)),
        ("build_epoch", [vec![0x08, 0x02], 1_700_000_000u64.to_be_bytes().to_vec()].concat()),
        ("database_type", string("Test-Country")),
        ("description", vec![0xE0]),
        ("ip_version", uint(0xA0, 4, 2)),
        ("languages", vec![0x00, 0x04]),
        ("node_count", uint(0xC0, 1, 4)),
        ("record_size", uint(0xA0, 24, 2)),
    ] {
        bytes.extend(string(key));
        bytes.extend(value);
    }

    bytes
}

fn gzipped(bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;

    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

/// A fresh place for this test's country database. Each test run names its files after its process,
/// so the files of runs that ended an hour or more ago are cleared here, or they'd pile up.
fn database_path(name: &str) -> std::path::PathBuf {
    let temp = std::env::temp_dir();
    let stale = |entry: &std::fs::DirEntry| {
        entry.file_name().to_string_lossy().starts_with("crustalis-analytics-")
            && entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age.as_secs() >= 3600))
    };
    for entry in std::fs::read_dir(&temp).into_iter().flatten().flatten() {
        if stale(&entry) {
            let _ = std::fs::remove_file(entry.path());
        }
    }

    let path = temp.join(format!("crustalis-analytics-{name}-{}.mmdb", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

fn with_countries() -> Application {
    let path = database_path("countries");
    std::fs::write(&path, country_database()).unwrap();
    app::testing::configure()
        .with_env("ANALYTICS_BATCH_SIZE", "1")
        .with_env("ANALYTICS_GEOIP_DATABASE", path.to_str().unwrap())
        .create()
}

#[cfg(module = "pages")]
/// A view's country and campaign: `country`, `utm_source`, `utm_medium`, `utm_campaign`.
type Visit = (Option<String>, Option<String>, Option<String>, Option<String>);

#[laravel::test(app = with_countries)]
async fn analytics_10_views_keep_the_country_and_campaign_never_the_address(app: Application) -> laravel::Result<()> {
    published_page().await?;

    app.get("/pages/hello?utm_source=Newsletter&utm_medium=email&utm_campaign=Spring")
        .header("user-agent", BROWSER)
        .with_ip([93, 184, 216, 34])
        .await
        .assert_ok();
    app.get("/pages/hello")
        .header("user-agent", OTHER_BROWSER)
        .with_ip([203, 0, 113, 7])
        .await
        .assert_ok();
    app.get("/pages/hello")
        .header("user-agent", BROWSER)
        .with_ip([10, 0, 0, 1])
        .await
        .assert_ok();

    let rows: Vec<Visit> = db::table("page_views")
        .select(["country", "utm_source", "utm_medium", "utm_campaign"])
        .order_by("id")
        .get()
        .await?;
    assert_eq!(
        rows[0],
        (Some("NL".into()), Some("newsletter".into()), Some("email".into()), Some("spring".into()))
    );
    assert_eq!(rows[1], (Some("JP".into()), None, None, None));
    assert_eq!(rows[2].0.as_deref(), Some("NL"), "the tiny database puts every low address in NL");
    let dump = format!("{rows:?}");
    for address in ["93.184.216.34", "203.0.113.7"] {
        assert!(!dump.contains(address));
    }

    analytics::aggregate().await?;
    let analyst = app::testing::staff_with(&["admin.access", "analytics.view"]).await?;
    app.get("/admin")
        .acting_as(&analyst)
        .await
        .assert_inertia()
        .equals("cards.analytics.countries.0.country", "NL")
        .equals("cards.analytics.countries.0.views", 2)
        .equals("cards.analytics.countries.1.country", "JP")
        .equals("cards.analytics.countrySource", "db-ip")
        .equals("cards.analytics.campaigns.0.source", "newsletter")
        .equals("cards.analytics.campaigns.0.campaign", "spring")
        .equals("cards.analytics.campaigns.0.visitors", 1)
        .missing("cards.analytics.campaigns.1");

    Ok(())
}

fn fetching_from_db_ip() -> Application {
    app::testing::configure()
        .with_env("ANALYTICS_GEOIP_DATABASE", database_path("db-ip").to_str().unwrap())
        .create()
}

fn fetching_from_maxmind() -> Application {
    app::testing::configure()
        .with_env("ANALYTICS_GEOIP_DATABASE", database_path("maxmind").to_str().unwrap())
        .with_env("ANALYTICS_MAXMIND_ACCOUNT_ID", "123")
        .with_env("ANALYTICS_MAXMIND_LICENSE_KEY", "secret")
        .create()
}

#[laravel::test(app = fetching_from_db_ip)]
async fn analytics_11_the_country_database_is_fetched_from_db_ip_and_checked(app: Application) -> laravel::Result<()> {
    let path = laravel::config().section::<app::modules::analytics::page_views::AnalyticsConfig>().geoip_database.clone();
    let http = client::fake()
        .with("https://download.db-ip.com/free/*", client::response().body(gzipped(&country_database())));

    app.command("analytics:geoip")
        .await
        .assert_successful()
        .assert_error_output_contains("from DB-IP");
    assert!(std::fs::metadata(&path).is_ok());
    http.assert_sent(|request| request.url().ends_with(".mmdb.gz"));
    assert_eq!(
        app::modules::analytics::countries::of([93, 184, 216, 34].into()).as_deref(),
        Some("NL")
    );

    // A current copy isn't fetched again.
    app.command("analytics:geoip")
        .await
        .assert_successful()
        .assert_error_output_contains("current");
    http.assert_sent_count(1);

    // Something that isn't a country database leaves the copy alone.
    let _broken = client::fake().with("https://download.db-ip.com/free/*", client::response().body(gzipped(b"not a database")));
    assert!(app::modules::analytics::countries::refresh(true).await.is_err());
    assert_eq!(std::fs::read(&path)?, country_database());

    Ok(())
}

#[laravel::test(app = fetching_from_maxmind)]
async fn analytics_12_maxmind_is_used_with_an_account_and_key(_app: Application) -> laravel::Result<()> {
    let mut archive = tar::Builder::new(Vec::new());
    let database = country_database();
    let mut header = tar::Header::new_gnu();
    header.set_size(database.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    archive.append_data(&mut header, "GeoLite2-Country_20270101/GeoLite2-Country.mmdb", &database[..])?;
    let http = client::fake().with(
        "https://download.maxmind.com/*",
        client::response().body(gzipped(&archive.into_inner()?)),
    );

    assert_eq!(
        app::modules::analytics::countries::refresh(false).await?,
        app::modules::analytics::countries::Refresh::Downloaded(app::modules::analytics::countries::Source::MaxMind)
    );
    http.assert_sent(|request| {
        request.url().contains("GeoLite2-Country") && request.header("authorization").is_some_and(|value| value.starts_with("Basic "))
    });

    Ok(())
}

async fn goal(kind: &str, target: &str) -> laravel::Result<u64> {
    let goal = create!(app::modules::analytics::goals::Goal { name: target, kind: kind, target: target }).await?;
    app::modules::analytics::goals::changed().await?;
    Ok(goal.id)
}

#[cfg(module = "pages")]
#[laravel::test(app = counted)]
async fn analytics_13_goals_are_reported_by_the_browser_and_counted(app: Application) -> laravel::Result<()> {
    published_page().await?;
    let page = goal("page", "/pages/hello").await?;
    let click = goal("click", "booked").await?;
    let form = goal("form", "contact").await?;
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/pages/hello")
        .header("user-agent", BROWSER)
        .await
        .assert_inertia()
        .satisfies("modules.analytics.goals", |goals: Vec<Value>| {
            goals == vec![json!({ "id": click, "event": "booked" }), json!({ "id": form, "event": "form:contact" })]
        })
        .equals("modules.analytics.vitals", true);

    for (agent, ip, id) in [
        (BROWSER, [203, 0, 113, 7], click),
        (BROWSER, [203, 0, 113, 7], click),
        (OTHER_BROWSER, [198, 51, 100, 9], click),
        (BROWSER, [203, 0, 113, 7], form),
        // Not counted: a bot, a goal that doesn't exist, a page goal (read from the views).
        ("Googlebot/2.1 (+http://www.google.com/bot.html)", [66, 249, 66, 1], click),
        (BROWSER, [203, 0, 113, 7], 999),
        (BROWSER, [203, 0, 113, 7], page),
    ] {
        app.post("/analytics/goals")
            .header("user-agent", agent)
            .with_ip(ip)
            .json(json!({ "goal": id }))
            .await
            .assert_status(204);
    }
    // Staff aren't counted, and nonsense is ignored.
    app.post("/analytics/goals").acting_as(&admin).json(json!({ "goal": click })).await.assert_status(204);
    app.post("/analytics/goals").header("user-agent", BROWSER).body("{").await.assert_status(204);
    app.assert_database_count("analytics_goal_hits", 4).await;

    analytics::aggregate().await?;
    let analyst = app::testing::staff_with(&["admin.access", "analytics.view"]).await?;
    app.get("/admin")
        .acting_as(&analyst)
        .await
        .assert_inertia()
        .satisfies("cards.analytics.goals", |goals: Vec<Value>| {
            let numbers = |name: &str| {
                goals
                    .iter()
                    .find(|goal| goal["name"] == name)
                    .map(|goal| (goal["conversions"].clone(), goal["visitors"].clone()))
            };
            numbers("booked") == Some((json!(3), json!(2)))
                && numbers("contact") == Some((json!(1), json!(1)))
                && numbers("/pages/hello") == Some((json!(1), json!(1)))
        });

    Ok(())
}

#[laravel::test]
async fn analytics_14_staff_add_and_remove_goals(app: Application) -> laravel::Result<()> {
    let manager = app::testing::staff_with(&["admin.access", "analytics.goals"]).await?;
    let analyst = app::testing::staff_with(&["admin.access", "analytics.view"]).await?;

    app.get("/admin/analytics/goals").acting_as(&analyst).await.assert_forbidden();
    for (kind, target) in [("page", "contact"), ("click", "Not a name"), ("form", "/forms/contact"), ("wish", "x")] {
        app.post("/admin/analytics/goals")
            .acting_as(&manager)
            .json(json!({ "name": "Goal", "kind": kind, "target": target }))
            .await
            .assert_unprocessable();
    }
    for (kind, target) in [("page", "/contact/thanks"), ("click", "https://shop.example.com/"), ("form", "contact")] {
        app.post("/admin/analytics/goals")
            .acting_as(&manager)
            .json(json!({ "name": "Goal", "kind": kind, "target": target }))
            .await
            .assert_redirect();
    }
    app.post("/admin/analytics/goals")
        .acting_as(&manager)
        .json(json!({ "name": "Again", "kind": "form", "target": "contact" }))
        .await
        .assert_unprocessable();

    let click = app::modules::analytics::goals::Goal::query()
        .filter(app::modules::analytics::goals::Goal::kind.eq("click"))
        .first()
        .await?
        .expect("added");
    app::modules::analytics::goals::record(click.id, &day(0), "aaaa").await?;
    app.get("/admin/analytics/goals")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("goals.0.name", "Goal")
        .missing("goals.3");

    app.delete(format!("/admin/analytics/goals/{}", click.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    app.assert_database_count("analytics_goals", 2).await;
    app.assert_database_count("analytics_goal_hits", 0).await;

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test(app = counted)]
async fn analytics_15_web_vitals_roll_up_to_the_75th_percentile(app: Application) -> laravel::Result<()> {
    for (lcp, ip) in [(1000.0, 1), (2000.0, 2), (3000.0, 3), (4000.0, 4)] {
        app.post("/analytics/vitals")
            .header("user-agent", BROWSER)
            .with_ip([203, 0, 113, ip])
            .json(json!({ "path": "/pages/hello", "metrics": [
                { "name": "LCP", "value": lcp },
                { "name": "INP", "value": 120 },
                { "name": "CLS", "value": 0.02 },
            ] }))
            .await
            .assert_status(204);
    }
    app.post("/analytics/vitals")
        .header("user-agent", BROWSER)
        .json(json!({ "path": "/", "metrics": [{ "name": "LCP", "value": 900 }] }))
        .await
        .assert_status(204);
    // Ignored: an unknown metric, an impossible value, a path that isn't a page, a bot.
    for (path, name, value, agent) in [
        ("/pages/hello", "FID", 10.0, BROWSER),
        ("/pages/hello", "LCP", -5.0, BROWSER),
        ("/settings/profile", "LCP", 100.0, BROWSER),
        ("/pages/hello", "LCP", 100.0, "Googlebot/2.1"),
    ] {
        app.post("/analytics/vitals")
            .header("user-agent", agent)
            .json(json!({ "path": path, "metrics": [{ "name": name, "value": value }] }))
            .await
            .assert_status(204);
    }
    app.assert_database_count("web_vitals", 13).await;

    analytics::aggregate().await?;
    let p75: Vec<(String, f64, i64)> = db::table("web_vital_totals")
        .select(["metric", "p75", "samples"])
        .filter(db::col("path").eq("/pages/hello"))
        .order_by("metric")
        .get()
        .await?;
    assert_eq!(
        p75,
        [("CLS".into(), 0.02, 4), ("INP".into(), 120.0, 4), ("LCP".into(), 3000.0, 4)]
    );

    let analyst = app::testing::staff_with(&["admin.access", "analytics.view"]).await?;
    app.get("/admin")
        .acting_as(&analyst)
        .await
        .assert_inertia()
        .equals("cards.analytics.slowPages.0.path", "/pages/hello")
        .equals("cards.analytics.slowPages.0.lcp", 3000.0)
        .equals("cards.analytics.slowPages.0.samples", 4)
        .equals("cards.analytics.slowPages.1.path", "/")
        .equals("cards.analytics.slowPages.1.inp", Value::Null);

    Ok(())
}

#[laravel::test]
async fn analytics_16_the_country_database_is_fetched_on_a_schedule(app: Application) {
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_contains("analytics:geoip");
}
