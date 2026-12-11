//! Browsers report Content-Security-Policy violations to /csp-reports; staff with
//! `csp_reports.view` read them in the admin, and `csp-reports:prune` drops old ones.

use app::models::User;
use app::modules::csp_reports::models::CspReport;
use app::testing::with_module;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

const REPORT_URI: &str = r#"{"csp-report":{"document-uri":"http://localhost/pages/about?token=secret",
    "violated-directive":"script-src-elem","effective-directive":"script-src-elem",
    "blocked-uri":"https://evil.example/x.js?id=1"}}"#;

const REPORT_TO: &str = r#"[{"type":"csp-violation","url":"http://localhost/blog","body":{
    "documentURL":"http://localhost/blog","effectiveDirective":"img-src",
    "blockedURL":"https://cdn.example/a.png","disposition":"enforce"}}]"#;

fn production_mode() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

async fn report(app: &Application, content_type: &str, body: &str) -> TestResponse {
    app.post("/csp-reports")
        .header("content-type", content_type)
        .body(body.to_owned())
        .await
}

#[laravel::test]
async fn csp_1_report_uri_reports_are_counted_without_visitor_details(app: Application) -> laravel::Result<()> {
    report(&app, "application/csp-report", REPORT_URI)
        .await
        .assert_no_content();

    let stored = CspReport::query().get().await?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].directive, "script-src-elem");
    assert_eq!(stored[0].blocked, "https://evil.example");
    assert_eq!(stored[0].document_path, "/pages/about");
    assert_eq!(stored[0].count, 1);

    Ok(())
}

#[laravel::test]
async fn csp_2_reporting_api_batches_are_counted(app: Application) -> laravel::Result<()> {
    report(&app, "application/reports+json", REPORT_TO)
        .await
        .assert_no_content();

    let stored = CspReport::query().get().await?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].directive, "img-src");
    assert_eq!(stored[0].blocked, "https://cdn.example");
    assert_eq!(stored[0].document_path, "/blog");

    Ok(())
}

#[laravel::test]
async fn csp_3_repeats_add_to_one_row(app: Application) -> laravel::Result<()> {
    for _ in 0..3 {
        report(&app, "application/csp-report", REPORT_URI)
            .await
            .assert_no_content();
    }

    let stored = CspReport::query().get().await?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].count, 3);

    Ok(())
}

#[laravel::test]
async fn csp_4_other_bodies_store_nothing(app: Application) -> laravel::Result<()> {
    report(&app, "application/json", REPORT_URI).await.assert_no_content();
    report(&app, "application/csp-report", "not json")
        .await
        .assert_no_content();

    assert_eq!(CspReport::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn csp_5_large_bodies_and_floods_are_refused(app: Application) {
    let large = format!(r#"{{"csp-report":{{"x":"{}"}}}}"#, "a".repeat(40 * 1024));
    report(&app, "application/csp-report", &large).await.assert_status(413);

    // The limit counts per minute: a slow machine mustn't cross into the next one halfway.
    app.freeze_time();
    for _ in 0..30 {
        report(&app, "application/csp-report", REPORT_URI)
            .await
            .assert_no_content();
    }
    report(&app, "application/csp-report", REPORT_URI)
        .await
        .assert_too_many_requests();
}

#[laravel::test]
async fn csp_6_reports_not_seen_for_30_days_are_pruned(app: Application) -> laravel::Result<()> {
    report(&app, "application/csp-report", REPORT_URI)
        .await
        .assert_no_content();

    app.travel(29.days());
    report(&app, "application/reports+json", REPORT_TO)
        .await
        .assert_no_content();

    app.travel(2.days());
    assert_eq!(CspReport::prune().await?, 1);

    let left = CspReport::query().get().await?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].directive, "img-src");

    Ok(())
}

#[laravel::test]
async fn csp_7_only_staff_with_the_permission_see_reports(app: Application) -> laravel::Result<()> {
    report(&app, "application/csp-report", REPORT_URI)
        .await
        .assert_no_content();
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/csp-reports")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/csp-reports/Index")
        .equals("reports.data.0.blocked", "https://evil.example")
        .equals("reports.data.0.count", 1);

    app.get("/admin/csp-reports")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = production_mode)]
async fn csp_8_the_policy_says_where_to_report(app: Application) {
    app.get("/")
        .await
        .assert_header_contains("content-security-policy", "/csp-reports; report-to csp")
        .assert_header_contains("reporting-endpoints", r#"csp="http"#)
        .assert_header_contains("reporting-endpoints", r#"/csp-reports""#);
}

fn switched_off() -> Application {
    with_module("csp_reports", false).with_env("APP_DEBUG", "false").create()
}

#[laravel::test(app = switched_off)]
async fn csp_9_switched_off_the_policy_names_no_endpoint(app: Application) {
    let response = app.get("/").await;
    response.assert_header_contains("content-security-policy", "default-src 'self'");
    let policy = response.header("content-security-policy").unwrap_or_default();
    assert!(!policy.contains("report-uri"), "{policy}");
    assert!(response.header("reporting-endpoints").is_none());

    app.post("/csp-reports")
        .header("content-type", "application/csp-report")
        .body(REPORT_URI.to_owned())
        .await
        .assert_not_found();
}

#[laravel::test]
async fn csp_10_old_reports_are_pruned_on_the_kernels_schedule(app: Application) {
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_contains("csp-reports:prune");

    app.command("csp-reports:prune")
        .await
        .assert_successful()
        .assert_error_output_contains("Deleted 0 old CSP report(s).");
}

#[laravel::test]
async fn csp_11_the_assistant_reads_the_reports(app: Application) -> laravel::Result<()> {
    report(&app, "application/csp-report", REPORT_URI).await.assert_no_content();
    report(&app, "application/reports+json", REPORT_TO).await.assert_no_content();
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    let config = laravel::config();

    let all = app::tools::call(&admin, &config, false, "csp_reports_list", json!({})).await.unwrap();
    assert_eq!(all["reports"].as_array().unwrap().len(), 2);
    let images = app::tools::call(&admin, &config, false, "csp_reports_list", json!({ "directive": "img-src" }))
        .await
        .unwrap();
    assert_eq!(images["reports"][0]["blocked"], "https://cdn.example");

    assert!(app::tools::call(&editor, &config, false, "csp_reports_list", json!({})).await.is_err());

    Ok(())
}
