//! Insights: requests and slow queries are counted without anything about visitors or the values
//! sent, errors are grouped and can be resolved, scheduled tasks keep their latest run, staff with
//! `insights.view` read it all, monitors read `/metrics` with the health token, and old counts are
//! pruned.

use app::models::{AuditLog, User};
use app::modules::insights::recorder::{self, Failure};
use app::testing::{staff_with, with_module};
use laravel::db::{self, col};
use laravel::testing::prelude::*;

/// The recorder's buffer is one per process, and any test's flush (the insights page, `/metrics`, a
/// test that moved the clock on) writes it to that test's database. Other modules' tests run with
/// insights off (`app::testing`), so only these share it: a test reading back what it counted tries
/// a few times, in case another of these took its counts in between.
const ATTEMPTS: usize = 5;

/// The module on, as on a site (tests switch it off unless they test it).
fn on() -> laravel::foundation::ApplicationBuilder {
    with_module("insights", true)
}

fn insights() -> Application {
    on().create()
}

/// Writes on every request, so a request's counts land in its own test's database.
fn counting() -> Application {
    on()
        .with_env("INSIGHTS_FLUSH_SECONDS", "0")
        .with_env("INSIGHTS_SLOW_QUERY_MS", "0")
        .create()
}

fn insights_off() -> Application {
    with_module("insights", false).create()
}

fn monitored() -> Application {
    on().with_env("HEALTH_TOKEN", "health-secret").create()
}

async fn routes_counted() -> laravel::Result<Vec<String>> {
    db::table("insight_requests").pluck("route").await
}

#[laravel::test(app = counting)]
async fn insights_1_requests_are_counted_by_route_pattern_never_by_path(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    let mut routes = Vec::new();
    for _ in 0..ATTEMPTS {
        app.delete("/admin/insights/errors/424242")
            .acting_as(&admin)
            .await
            .assert_not_found();

        routes = routes_counted().await?;
        if routes.contains(&"/admin/insights/errors/{id}".to_owned()) {
            break;
        }
    }
    assert!(routes.contains(&"/admin/insights/errors/{id}".to_owned()), "{routes:?}");
    assert!(routes.iter().all(|route| !route.contains("424242")), "{routes:?}");

    let method: Option<String> = db::table("insight_requests")
        .filter(col("route").eq("/admin/insights/errors/{id}"))
        .value("method")
        .await?;
    assert_eq!(method.as_deref(), Some("DELETE"));

    Ok(())
}

#[laravel::test(app = counting)]
async fn insights_2_slow_queries_keep_their_sql_but_never_the_values(_app: Application) -> laravel::Result<()> {
    db::table("users")
        .filter(col("email").eq("secret-person@example.test"))
        .count()
        .await?;
    recorder::flush().await?;

    let queries: Vec<String> = db::table("insight_queries").pluck("sql").await?;
    assert!(
        queries.iter().any(|sql| sql.contains("users") && sql.contains('?')),
        "{queries:?}"
    );
    assert!(queries.iter().all(|sql| !sql.contains("secret-person")), "{queries:?}");
    // Its own writes aren't counted, or every flush would count itself.
    assert!(queries.iter().all(|sql| !sql.contains("insight_")), "{queries:?}");

    Ok(())
}

#[laravel::test(app = insights)]
async fn insights_3_the_page_needs_the_modules_permission(app: Application) -> laravel::Result<()> {
    let viewer = staff_with(&["admin.access", "insights.view"]).await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.get("/admin/insights")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .component("admin/insights/Index")
        .equals("range", "24h");
    app.get("/admin/insights/logs")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .component("admin/insights/Logs");
    app.get("/admin/insights").await.assert_redirect_to("/login");
    app.get("/admin/insights").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/insights/logs").acting_as(&customer).await.assert_forbidden();

    Ok(())
}

#[laravel::test(app = counting)]
async fn insights_4_the_page_adds_up_what_was_counted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let logins = |page: &laravel::inertia::AssertablePage| {
        page.prop("routes")
            .and_then(|routes| routes.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .find(|line| line["label"] == "/login" && line["detail"] == "GET")
            .and_then(|line| line["count"].as_i64())
            .unwrap_or_default()
    };

    let mut page = None;
    for _ in 0..ATTEMPTS {
        app.get("/login").await.assert_ok();
        app.get("/login").await.assert_ok();

        let shown = app
            .get("/admin/insights?range=1h")
            .acting_as(&admin)
            .await
            .assert_inertia();
        let counted = logins(&shown) >= 2;
        page = Some(shown);
        if counted {
            break;
        }
    }
    let page = page.expect("at least one attempt");
    page.equals("range", "1h");
    assert!(logins(&page) >= 2, "{:?}", page.prop("routes"));
    assert!(page.prop("summary.requests").and_then(|count| count.as_i64()).unwrap_or_default() >= 2);
    page.satisfies("chart", |chart: Vec<serde_json::Value>| !chart.is_empty());

    Ok(())
}

#[laravel::test(app = insights)]
async fn insights_5_errors_are_grouped_scrubbed_and_resolved(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let error = laravel::Error::msg("the call failed for jane@example.test with token=abcdef1234567890abcdef");
    recorder::record_error(Failure::of(&error)).await?;
    recorder::record_error(Failure::of(&error)).await?;

    let page = app.get("/admin/insights").acting_as(&admin).await.assert_inertia();
    page.equals("errors.0.count", 2);
    let message = page
        .prop("errors.0.message")
        .and_then(|message| message.as_str())
        .unwrap_or_default()
        .to_owned();
    assert!(!message.contains("jane@example.test"), "{message}");
    assert!(!message.contains("abcdef1234567890abcdef"), "{message}");
    let id = page.prop("errors.0.id").and_then(|id| id.as_u64()).unwrap_or_default();

    app.delete(format!("/admin/insights/errors/{id}"))
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(db::table("insight_errors").count().await?, 0);
    assert_eq!(
        AuditLog::query()
            .filter(AuditLog::event.eq("insights.error_resolved"))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test(app = insights)]
async fn insights_6_reported_server_errors_are_recorded_and_404s_are_not(_app: Application) -> laravel::Result<()> {
    use app::modules::insights::MODULE;
    use cms_kernel::modules::Module;

    // Expected outcomes (a 404) are not errors.
    MODULE.report(&laravel::abort(404));
    MODULE.report(&laravel::Error::msg("a real failure"));

    for _ in 0..50 {
        if db::table("insight_errors").count().await? > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let kinds: Vec<String> = db::table("insight_errors").pluck("message").await?;
    assert_eq!(kinds, vec!["a real failure".to_owned()]);

    Ok(())
}

#[laravel::test(app = insights)]
async fn insights_7_scheduled_tasks_keep_their_latest_run(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    recorder::record_run("links:check", "ok", 1200, None).await?;
    recorder::record_run("links:check", "failed", 30, Some("the network was down")).await?;

    app.get("/admin/insights")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("tasks.0.task", "links:check")
        .equals("tasks.0.runs", 2)
        .equals("tasks.0.failures", 1)
        .equals("tasks.0.lastStatus", "failed")
        .equals("tasks.0.lastError", "the network was down");

    Ok(())
}

#[laravel::test(app = insights)]
async fn insights_13_a_task_that_starts_failing_tells_admins_once(_app: Application) -> laravel::Result<()> {
    let events = laravel::event::fake();

    recorder::finished("links:check", 900, None).await?;
    recorder::finished("links:check", 40, Some("the network was down")).await?;
    recorder::finished("links:check", 40, Some("the network was down")).await?;

    events.assert_dispatched_times::<app::notices::Notice>(1);
    events.assert_dispatched_where::<app::notices::Notice>(|notice| {
        notice.kind == "insights.task_failed"
            && notice.url.as_deref() == Some("/admin/insights")
            && notice.params == [("task".to_owned(), "links:check".to_owned())]
    });

    Ok(())
}

#[laravel::test(app = monitored)]
async fn insights_8_monitors_read_metrics_with_the_health_token(app: Application) -> laravel::Result<()> {
    app.get("/metrics").await.assert_unauthorized();
    app.get("/metrics")
        .header("authorization", "Bearer wrong")
        .await
        .assert_unauthorized();

    let response = app.get("/metrics").header("authorization", "Bearer health-secret").await;
    response.assert_ok().assert_header("cache-control", "no-store");
    let body = response.text();
    assert!(body.contains("# TYPE cms_queue_failed gauge"), "{body}");
    assert!(body.contains("cms_queue_failed 0"), "{body}");

    Ok(())
}

#[laravel::test(app = insights)]
async fn insights_9_metrics_are_hidden_without_a_token(app: Application) {
    app.get("/metrics").await.assert_not_found();
}

#[laravel::test(app = insights)]
async fn insights_10_old_counts_are_pruned(_app: Application) -> laravel::Result<()> {
    let now = laravel::now().timestamp().as_second();
    for (bucket, route) in [(now - 30 * 86_400, "/old"), (recorder::bucket(now), "/new")] {
        db::table("insight_requests")
            .insert(db::values! { bucket: bucket, method: "GET", route: route, count: 1i64 })
            .await?;
    }

    assert_eq!(recorder::prune(7).await?, 1);
    assert_eq!(routes_counted().await?, vec!["/new".to_owned()]);

    Ok(())
}

#[laravel::test(app = insights)]
async fn insights_11_the_log_page_says_when_nothing_is_written(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin/insights/logs?day=../../.env")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("entries", json!([]));

    Ok(())
}

#[laravel::test(app = insights_off)]
async fn insights_12_the_module_can_be_switched_off(app: Application) {
    app.get("/admin/insights").await.assert_not_found();
}
