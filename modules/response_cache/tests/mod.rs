//! Guests get the pages a site chose from the cache until any data a page may show changes: a write
//! that commits empties it, a rolled-back one or a visitor's page view doesn't. Signed-in people,
//! messages from the previous request and unknown query parameters always get a fresh page.

#![cfg(module = "pages")]

use app::models::{AuditLog, User};
use app::support::content_cache;
use app::testing::{staff_with, with_module};
use cms_module_pages::models::Page;
use cms_module_response_cache::rules::Rules;
use cms_module_response_cache::Stats;
use cms_module_response_cache::changes::DATA_VERSION;
use cms_module_response_cache::serve::HEADER;
use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::prelude::*;

/// Caches `routes` on the current site.
async fn cache(routes: &[&str]) -> laravel::Result<()> {
    Rules {
        on: true,
        routes: routes.iter().map(|route| (*route).to_owned()).collect(),
        ..Rules::default()
    }
    .save()
    .await
}

async fn published(slug: &str, title: &str) -> laravel::Result<Page> {
    create!(Page::factory().published() { title: title, slug: slug, body: "Hello" }).await
}

/// Changes a title the way any code might, through the query builder.
async fn retitle(page: &Page, title: &str) -> laravel::Result<()> {
    db::table("pages")
        .filter(col("id").eq(page.id))
        .update(db::values! { title: title })
        .await?;

    Ok(())
}

#[laravel::test]
async fn response_cache_1_a_chosen_page_is_built_once_then_served_from_the_cache(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    cache(&["/pages/{*path}"]).await?;

    let first = app.get("/pages/about").await;
    first.assert_ok().assert_header(HEADER, "miss");
    let second = app.get("/pages/about").await;
    second.assert_ok().assert_header(HEADER, "hit");
    second.assert_inertia().equals("page.title", "About us");
    assert_eq!(
        second.header("content-type"),
        first.header("content-type"),
        "a cached page keeps its headers"
    );

    Ok(())
}

#[laravel::test]
async fn response_cache_2_a_committed_write_empties_the_cache_and_a_rolled_back_one_doesnt(
    app: Application,
) -> laravel::Result<()> {
    let page = published("about", "About us").await?;
    cache(&["/pages/{*path}"]).await?;
    app.get("/pages/about").await.assert_header(HEADER, "miss");

    let failed: laravel::Result<()> = db::transaction(async |_| {
        retitle(&page, "Never saved").await?;
        Err(laravel::Error::msg("changed my mind"))
    })
    .await;
    assert!(failed.is_err());
    app.get("/pages/about")
        .await
        .assert_header(HEADER, "hit")
        .assert_inertia()
        .equals("page.title", "About us");

    db::transaction(async |_| retitle(&page, "About the team").await).await?;
    app.get("/pages/about")
        .await
        .assert_header(HEADER, "miss")
        .assert_inertia()
        .equals("page.title", "About the team");

    // Outside a transaction too.
    retitle(&page, "Who we are").await?;
    app.get("/pages/about")
        .await
        .assert_header(HEADER, "miss")
        .assert_inertia()
        .equals("page.title", "Who we are");

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn response_cache_3_a_save_in_the_admin_shows_on_the_very_next_visit(app: Application) -> laravel::Result<()> {
    let page = published("news", "First").await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    cache(&["/pages/{*path}"]).await?;
    app.get("/pages/news").await.assert_header(HEADER, "miss");
    app.get("/pages/news").await.assert_header(HEADER, "hit");

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "title": "Second", "slug": "news", "body": "two", "status": "published" }))
        .await
        .assert_redirect();

    app.get("/pages/news")
        .await
        .assert_header(HEADER, "miss")
        .assert_inertia()
        .equals("page.title", "Second");

    Ok(())
}

#[laravel::test]
async fn response_cache_4_what_visitors_leave_behind_doesnt_empty_it(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    cache(&["/pages/{*path}"]).await?;
    app.get("/pages/about").await.assert_header(HEADER, "miss");

    // The audit log, and the missing addresses the redirects module notes, are written while
    // people browse; no page shows them.
    app::support::audit::Entry::new("test.noted", "Noted").record().await;
    app.get("/pages/missing-page").await.assert_not_found();

    app.get("/pages/about").await.assert_header(HEADER, "hit");

    Ok(())
}

#[laravel::test]
async fn response_cache_5_signed_in_people_and_messages_get_a_fresh_page(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    let member = User::factory().create().await?;
    cache(&["/pages/{*path}"]).await?;
    app.get("/pages/about").await.assert_header(HEADER, "miss");

    app.get("/pages/about")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_header_missing(HEADER);
    app.get("/pages/about")
        .with_session(json!({ "status": "Thanks for your message." }))
        .await
        .assert_ok()
        .assert_header_missing(HEADER)
        .assert_inertia()
        .equals("status", "Thanks for your message.");
    app.get("/pages/about")
        .with_session(json!({ "errors": { "email": ["Enter your email address."] } }))
        .await
        .assert_header_missing(HEADER);

    app.get("/pages/about").await.assert_header(HEADER, "hit");

    Ok(())
}

#[laravel::test]
async fn response_cache_6_only_chosen_routes_and_allowed_parameters_are_cached(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    app.get("/pages/about").await.assert_ok().assert_header_missing(HEADER);

    cache(&["/pages/{*path}"]).await?;
    app.get("/blog").await.assert_ok().assert_header_missing(HEADER);
    app.get("/pages/about?utm_source=mail").await.assert_ok().assert_header_missing(HEADER);
    app.get("/pages/about?preview=secret").await.assert_ok().assert_header_missing(HEADER);

    // An allowed parameter gets its own copy.
    app.get("/pages/about?page=2").await.assert_header(HEADER, "miss");
    app.get("/pages/about").await.assert_header(HEADER, "miss");
    app.get("/pages/about?page=2").await.assert_header(HEADER, "hit");

    // Another host (a forged `Host` header, say) gets a copy of its own.
    app.get("/pages/about")
        .header("host", "elsewhere.example")
        .await
        .assert_header(HEADER, "miss");
    app.get("/pages/about").await.assert_header(HEADER, "hit");

    // A page that isn't there is never kept.
    app.get("/pages/nowhere").await.assert_not_found().assert_header_missing(HEADER);
    app.get("/pages/nowhere").await.assert_not_found().assert_header_missing(HEADER);

    // Turned off, nothing is served from the cache.
    Rules {
        on: false,
        ..Rules::of_site().await?
    }
    .save()
    .await?;
    app.get("/pages/about").await.assert_ok().assert_header_missing(HEADER);

    Ok(())
}

#[laravel::test]
async fn response_cache_7_inertia_visits_and_full_pages_are_kept_apart(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    cache(&["/pages/{*path}"]).await?;

    let html = app.get("/pages/about").await;
    html.assert_header(HEADER, "miss");
    let version = html.assert_inertia().page().version.clone();

    let visit = || {
        app.get("/pages/about")
            .header("x-inertia", "true")
            .header("x-inertia-version", &version)
    };
    visit().await.assert_header(HEADER, "miss").assert_header("x-inertia", "true");
    let cached = visit().await;
    cached.assert_header(HEADER, "hit").assert_header("x-inertia", "true");
    assert!(cached.text().starts_with('{'), "an Inertia visit gets the page's JSON");

    // A partial reload asks for other props, so it gets its own copy.
    visit()
        .header("x-inertia-partial-component", "Page")
        .header("x-inertia-partial-data", "page")
        .await
        .assert_header(HEADER, "miss");

    app.get("/pages/about").await.assert_header(HEADER, "hit");

    Ok(())
}

/// The nonce in a response's content security policy.
fn policy_nonce(response: &laravel::testing::TestResponse) -> Option<String> {
    let policy = response.header("content-security-policy")?;
    let start = policy.find("'nonce-")? + "'nonce-".len();
    let length = policy[start..].find('\'')?;

    Some(policy[start..start + length].to_owned())
}

/// Outside debug mode, where pages get a content security policy.
fn in_production_mode() -> Application {
    app::testing::configure().with_envs([("APP_DEBUG", "false")]).create()
}

#[laravel::test(app = in_production_mode)]
async fn response_cache_8_every_cached_page_carries_this_requests_script_nonce(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    cache(&["/pages/{*path}"]).await?;

    let first = app.get("/pages/about").await;
    let second = app.get("/pages/about").await;
    second.assert_header(HEADER, "hit");

    let old = policy_nonce(&first).expect("the policy names a nonce");
    let new = policy_nonce(&second).expect("the policy names a nonce");
    assert!(first.text().contains(&format!("nonce=\"{old}\"")));
    assert_ne!(old, new);
    assert!(second.text().contains(&format!("nonce=\"{new}\"")));
    assert!(!second.text().contains(&old), "the stored nonce is replaced");

    Ok(())
}

#[laravel::test]
async fn response_cache_9_a_content_change_without_a_write_empties_the_sites_cache(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    cache(&["/pages/{*path}"]).await?;
    app.get("/pages/about").await.assert_header(HEADER, "miss");
    app.get("/pages/about").await.assert_header(HEADER, "hit");

    // What `pages:publish-scheduled` does when a scheduled page goes live.
    content_cache::changed().await?;

    app.get("/pages/about").await.assert_header(HEADER, "miss");

    Ok(())
}

#[cfg(module = "feature_flags")]
#[laravel::test]
async fn response_cache_10_each_visitors_feature_flags_get_their_own_copy(app: Application) -> laravel::Result<()> {
    use cms_module_feature_flags::models::FeatureFlag;

    const AGREED: &str = "v1.10.0f8fad5b-d9cb-469f-a165-70867728950e";
    create!(FeatureFlag::factory() { key: "rollout", state: "some", percent: 100 }).await?;
    cache(&["/"]).await?;

    app.get("/")
        .await
        .assert_header(HEADER, "miss")
        .assert_inertia()
        .equals("modules.feature_flags.flags.rollout", false);
    app.get("/")
        .cookie("cms_consent", AGREED)
        .await
        .assert_header(HEADER, "miss")
        .assert_inertia()
        .equals("modules.feature_flags.flags.rollout", true);

    app.get("/")
        .await
        .assert_header(HEADER, "hit")
        .assert_inertia()
        .equals("modules.feature_flags.flags.rollout", false);
    app.get("/")
        .cookie("cms_consent", AGREED)
        .await
        .assert_header(HEADER, "hit")
        .assert_inertia()
        .equals("modules.feature_flags.flags.rollout", true);

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn response_cache_11_staff_with_the_permission_choose_what_is_cached(app: Application) -> laravel::Result<()> {
    let manager = staff_with(&["admin.access", "response_cache.manage"]).await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    published("about", "About us").await?;

    app.get("/admin/response-cache")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/response_cache/Index")
        .equals("rules.on", false)
        .satisfies("offered", |offered: Vec<String>| {
            ["/", "/pages/{*path}", "/blog/{*path}"]
                .iter()
                .all(|route| offered.iter().any(|offered| offered == route))
        });
    app.get("/admin/response-cache").await.assert_redirect_to("/login");
    app.get("/admin/response-cache").acting_as(&editor).await.assert_forbidden();

    app.put("/admin/response-cache")
        .acting_as(&manager)
        .json(json!({
            "on": true,
            "routes": ["/pages/{*path}", " /events ", "/events"],
            "lifetime": 60,
            "max_pages": 500,
            "parameters": ["page", "sort"],
        }))
        .await
        .assert_redirect();
    // The save is the last change, as every process sees it.
    app.get("/admin/response-cache")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("lastChange.table", "settings");
    let rules = Rules::of_site().await?;
    assert!(rules.on);
    assert_eq!(rules.routes, ["/pages/{*path}", "/events"]);
    assert_eq!((rules.lifetime, rules.max_pages), (60, 500));
    assert_eq!(rules.parameters, ["page", "sort"]);
    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("response_cache.updated"))
            .first()
            .await?
            .is_some()
    );

    app.get("/pages/about").await.assert_header(HEADER, "miss");
    app.get("/pages/about").await.assert_header(HEADER, "hit");

    app.delete("/admin/response-cache").acting_as(&manager).await.assert_redirect();
    app.get("/pages/about").await.assert_header(HEADER, "miss");
    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("response_cache.cleared"))
            .first()
            .await?
            .is_some()
    );

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn response_cache_12_rules_that_cant_work_are_refused(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let save = |rules: serde_json::Value| app.put("/admin/response-cache").acting_as(&admin).json(rules);

    save(json!({ "on": true, "routes": ["pages"], "lifetime": 60, "max_pages": 500, "parameters": [] }))
        .await
        .assert_invalid(&["routes"]);
    save(json!({ "on": true, "routes": ["/admin/pages"], "lifetime": 60, "max_pages": 500, "parameters": [] }))
        .await
        .assert_invalid(&["routes"]);
    // Every problem at once, so staff fix them in one go.
    save(json!({ "on": true, "routes": ["/a b"], "lifetime": 0, "max_pages": 5, "parameters": ["a b"] }))
        .await
        .assert_invalid(&["routes", "lifetime", "max_pages", "parameters"]);
    // Live validation asks the same.
    app.put("/admin/response-cache")
        .acting_as(&admin)
        .header("precognition", "true")
        .json(json!({ "on": true, "routes": ["/admin/pages"], "lifetime": 60, "max_pages": 500, "parameters": [] }))
        .await
        .assert_invalid(&["routes"]);
    save(json!({ "on": true, "routes": [], "lifetime": 99999, "max_pages": 500, "parameters": [] }))
        .await
        .assert_invalid(&["lifetime"]);

    assert!(!Rules::of_site().await?.on, "nothing was saved");

    Ok(())
}

#[cfg(module = "admin")]
fn admin_service() -> Application {
    app::testing::configure().with_env("APP_ROLE", "admin").create()
}

/// On a separate admin service, where every path is the admin's, the site's routes can still be
/// chosen, and only the admin's are refused (CACHE-12).
#[cfg(module = "admin")]
#[laravel::test(app = admin_service)]
async fn response_cache_12_the_admin_service_saves_the_sites_routes(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let save = |routes: serde_json::Value| {
        app.put("/admin/response-cache").acting_as(&admin).json(
            json!({ "on": true, "routes": routes, "lifetime": 60, "max_pages": 500, "parameters": ["page"] }),
        )
    };

    save(json!(["/", "/pages/{*path}"])).await.assert_redirect();
    assert_eq!(Rules::of_site().await?.routes, ["/", "/pages/{*path}"]);
    save(json!(["/admin/pages"])).await.assert_invalid(&["routes"]);

    Ok(())
}

/// A write outside any request (a queue worker's, a command's) counts in the background, without
/// waiting for a request on that process (CACHE-2).
#[laravel::test]
async fn response_cache_2_a_write_outside_a_request_counts_in_the_background(_app: Application) -> laravel::Result<()> {
    let page = published("about", "About us").await?;
    let before: Option<i64> = laravel::cache::get(DATA_VERSION).await?;

    retitle(&page, "Moved on").await?;
    let mut counted = false;
    for _ in 0..40 {
        if laravel::cache::get::<i64>(DATA_VERSION).await? != before {
            counted = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(counted, "the write was counted without a request");

    Ok(())
}

/// A schema change (a migration) empties the cache too, counted at the next request rather than in
/// the background while the migration's transaction is still open (CACHE-2).
#[laravel::test]
async fn response_cache_2_a_schema_change_counts_at_the_next_request(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    cache(&["/pages/{*path}"]).await?;
    app.get("/pages/about").await.assert_header(HEADER, "miss");
    app.get("/pages/about").await.assert_header(HEADER, "hit");

    db::query!("CREATE TABLE response_cache_scratch (id integer)").statement().await?;
    app.get("/pages/about").await.assert_header(HEADER, "miss");

    Ok(())
}

/// The counts on the admin screen add up what every process served: on a split deployment, the
/// admin service shows the site service's visits (CACHE-11).
#[laravel::test]
async fn response_cache_11_every_process_counts_together(_app: Application) -> laravel::Result<()> {
    let (site_server, other_site_server, admin_server) = (Stats::default(), Stats::default(), Stats::default());
    assert!(admin_server.of_site().await?.since.is_none(), "nothing counted yet");

    site_server.hit();
    site_server.hit();
    other_site_server.miss();
    other_site_server.stored();
    site_server.of_site().await?;
    other_site_server.of_site().await?;

    let counted = admin_server.of_site().await?;
    assert_eq!((counted.hits, counted.misses, counted.stored), (2, 1, 1));
    assert!(counted.since.is_some());

    Ok(())
}

/// The audit log's descriptions, and the rules' messages, are in Japanese too (CACHE-11).
#[laravel::test]
async fn response_cache_11_its_audit_entries_are_translated(_app: Application) -> laravel::Result<()> {
    for description in [
        "Cached 3 route(s) for visitors",
        "Turned the response cache off",
        "Emptied the response cache",
        "“/a b” isn't a public route: start it with /, without spaces or a query.",
    ] {
        assert_ne!(
            app::support::i18n::translate("ja", description),
            description,
            "no Japanese for {description}"
        );
    }

    Ok(())
}

#[laravel::test]
async fn response_cache_14_every_table_left_out_exists(_app: Application) -> laravel::Result<()> {
    // A misspelt table would leave the real one counted, and the cache emptied on every visit.
    let connection = db::default_connection()?;
    for table in app::modules::traffic_tables() {
        assert!(
            connection.schema().has_table(table).await?,
            "{table} is left out but isn't a table"
        );
    }

    Ok(())
}

#[laravel::test]
async fn response_cache_15_pages_expire_and_odd_addresses_cant_fill_the_cache(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    Rules {
        on: true,
        routes: vec!["/pages/{*path}".to_owned()],
        lifetime: 30,
        max_pages: 10,
        ..Rules::default()
    }
    .save()
    .await?;

    // Ten copies at most for this version of the data; the eleventh is built each time.
    for page in 1..=11 {
        app.get(format!("/pages/about?page={page}")).await.assert_header(HEADER, "miss");
    }
    app.get("/pages/about?page=10").await.assert_header(HEADER, "hit");
    app.get("/pages/about?page=11").await.assert_header(HEADER, "miss");

    // However quiet the site, a page is built again once its lifetime is over.
    app.travel(31.minutes());
    app.get("/pages/about?page=10").await.assert_header(HEADER, "miss");

    Ok(())
}

#[laravel::test(app = response_cache_off)]
async fn response_cache_13_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    published("about", "About us").await?;
    cache(&["/pages/{*path}"]).await?;

    app.get("/admin/response-cache").await.assert_not_found();
    app.get("/pages/about").await.assert_ok().assert_header_missing(HEADER);
    app.get("/pages/about").await.assert_ok().assert_header_missing(HEADER);

    Ok(())
}

fn response_cache_off() -> Application {
    with_module("response_cache", false).create()
}
