//! Click paths: what a beacon keeps, who's never recorded, and the admin's visitors and timeline.

use app::models::User;
use app::testing::{staff_with, with_module};
use laravel::db::{self, values};
use laravel::testing::prelude::*;

const BROWSER: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";
const OTHER_BROWSER: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) Gecko/20100101 Firefox/133.0";

#[derive(db::FromRow, Debug)]
struct Row {
    visitor: String,
    kind: String,
    path: String,
    element: Option<String>,
    label: Option<String>,
    target: Option<String>,
}

async fn rows() -> laravel::Result<Vec<Row>> {
    db::table("click_events")
        .select(["visitor", "kind", "path", "element", "label", "target"])
        .order_by("id")
        .get()
        .await
}

fn a_visit() -> serde_json::Value {
    json!({ "events": [
        { "kind": "view", "path": "/pricing?plan=pro", "ago": 4000 },
        {
            "kind": "click",
            "path": "/pricing",
            "element": "main › a#signup",
            "label": "Sign up as anna@example.com",
            "target": "https://shop.example.com/cart?id=9",
            "ago": 2000,
        },
        { "kind": "view", "path": "/about", "ago": 1000 },
    ] })
}

#[laravel::test]
async fn clicks_1_a_beacon_keeps_pages_and_clicks_without_anything_personal(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/clicks")
        .header("user-agent", BROWSER)
        .with_ip([203, 0, 113, 7])
        .json(a_visit())
        .await;
    response.assert_no_content();
    for cookie in response.headers().get_all("set-cookie") {
        let cookie = cookie.to_str().unwrap_or_default().to_ascii_lowercase();
        assert!(!cookie.contains("click") && !cookie.contains("visitor"), "{cookie} was set");
    }
    app.post("/clicks")
        .header("user-agent", OTHER_BROWSER)
        .with_ip([198, 51, 100, 9])
        .json(json!({ "events": [{ "kind": "view", "path": "/" }] }))
        .await
        .assert_no_content();

    let rows = rows().await?;
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].kind, "view");
    assert_eq!(rows[0].path, "/pricing");
    assert_eq!(rows[1].kind, "click");
    assert_eq!(rows[1].element.as_deref(), Some("main › a#signup"));
    assert_eq!(rows[1].label.as_deref(), Some("Sign up as"));
    assert_eq!(rows[1].target.as_deref(), Some("shop.example.com"));
    assert_eq!(rows[2].path, "/about");
    // One visitor's events link up that day; someone else is someone else.
    assert_eq!(rows[0].visitor, rows[2].visitor);
    assert_ne!(rows[0].visitor, rows[3].visitor);
    assert_eq!(rows[0].visitor.len(), 16);

    let dump = format!("{rows:?}");
    for personal in ["203.0.113.7", "198.51.100.9", "Chrome", "Firefox", "Mozilla", "anna@example.com", "id=9"] {
        assert!(!dump.contains(personal), "{personal} was stored");
    }

    Ok(())
}

#[laravel::test]
async fn clicks_2_signed_in_people_bots_and_opt_outs_are_never_recorded(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.post("/clicks")
        .header("user-agent", BROWSER)
        .acting_as(&member)
        .json(a_visit())
        .await
        .assert_no_content();
    app.post("/clicks")
        .header("user-agent", "Googlebot/2.1 (+http://www.google.com/bot.html)")
        .json(a_visit())
        .await
        .assert_no_content();
    app.post("/clicks")
        .header("user-agent", BROWSER)
        .header("sec-gpc", "1")
        .json(a_visit())
        .await
        .assert_no_content();
    app.post("/clicks")
        .header("user-agent", BROWSER)
        .header("dnt", "1")
        .json(a_visit())
        .await
        .assert_no_content();
    app.assert_database_count("click_events", 0).await;

    Ok(())
}

#[laravel::test]
async fn clicks_3_account_pages_secret_links_and_junk_are_dropped(app: Application) -> laravel::Result<()> {
    app.post("/clicks")
        .header("user-agent", BROWSER)
        .json(json!({ "events": [
            { "kind": "view", "path": "/settings/profile" },
            { "kind": "view", "path": "/preview/Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4z" },
            { "kind": "view", "path": "https://elsewhere.example/" },
            { "kind": "typed", "path": "/" },
            { "kind": "view", "path": "/", "ago": 3_600_000 },
            { "kind": "view", "path": "/kept" },
        ] }))
        .await
        .assert_no_content();
    app.post("/clicks")
        .header("user-agent", BROWSER)
        .body("not json")
        .await
        .assert_no_content();

    let rows = rows().await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path, "/kept");

    Ok(())
}

#[laravel::test]
async fn clicks_4_pausing_in_settings_stops_recording(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.put("/admin/settings/modules/clicks")
        .acting_as(&admin)
        .json(json!({ "values": { "record": false } }))
        .await
        .assert_redirect();
    app.post("/clicks")
        .header("user-agent", BROWSER)
        .json(a_visit())
        .await
        .assert_no_content();
    app.assert_database_count("click_events", 0).await;

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn clicks_5_staff_see_the_days_visitors_and_each_ones_path(app: Application) -> laravel::Result<()> {
    let viewer = staff_with(&["admin.access", "clicks.view"]).await?;
    app.post("/clicks")
        .header("user-agent", BROWSER)
        .json(a_visit())
        .await
        .assert_no_content();
    let visitor = rows().await?[0].visitor.clone();
    let today = laravel::now().format("%Y-%m-%d").to_string();

    app.get("/admin/clicks")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .component("admin/clicks/Index")
        .equals("day", &today)
        .equals("total", 1)
        .equals("views", 2)
        .equals("clicks", 1)
        .equals("visitors.0.visitor", &visitor)
        .equals("visitors.0.events", 3)
        .equals("topElements.0.label", "Sign up as")
        .equals("topElements.0.clicks", 1);

    app.get(format!("/admin/clicks/{visitor}?day={today}"))
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .component("admin/clicks/Show")
        .has_count("events", 3)
        .equals("events.0.path", "/pricing")
        .equals("events.1.kind", "click")
        .equals("events.2.path", "/about")
        .missing("events.0.site_id");

    app.get("/admin/clicks/0000000000000000")
        .acting_as(&viewer)
        .await
        .assert_not_found();

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn clicks_6_the_admin_pages_need_the_modules_permission(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.get("/admin/clicks").await.assert_redirect_to("/login");
    app.get("/admin/clicks").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/clicks").acting_as(&customer).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn clicks_7_old_events_are_pruned(app: Application) -> laravel::Result<()> {
    app.post("/clicks")
        .header("user-agent", BROWSER)
        .json(a_visit())
        .await
        .assert_no_content();
    db::table("click_events")
        .filter(db::col("kind").eq("click"))
        .update(values! { created_at: laravel::now().minus(31.days()).timestamp() })
        .await?;

    app.command("clicks:prune").await.assert_successful();
    app.assert_database_count("click_events", 2).await;

    Ok(())
}

#[laravel::test(app = clicks_off)]
async fn clicks_8_the_module_can_be_switched_off(app: Application) {
    app.post("/clicks").json(a_visit()).await.assert_not_found();
    app.get("/admin/clicks").await.assert_not_found();
}

fn clicks_off() -> Application {
    with_module("clicks", false).create()
}
