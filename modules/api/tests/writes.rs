//! What the API checks before every write (`src/writes.rs`): the websites staff let write from a
//! browser, and the write limits per token and per site. And the recent writes staff see under
//! Admin → Settings → API.

use app::models::{AuditLog, User};
use app::modules::api::models::PersonalAccessToken;
use app::modules::api::settings::{self, ApiSettings};
use app::testing::sudo;
use laravel::testing::prelude::*;
use serde_json::json;

use super::content::{admin, allow_writing, bearer, token};

async fn allow(change: impl FnOnce(&mut ApiSettings)) -> laravel::Result<()> {
    allow_writing(&["pages"], &[]).await?;
    let mut settings = ApiSettings::of_site().await?;
    change(&mut settings);
    settings.save().await
}

fn draft(app: &Application, token: &str, title: &str) -> laravel::testing::TestRequest {
    app.post("/api/v1/content/page")
        .header("authorization", bearer(token))
        .json(json!({ "title": title, "body": "Hi" }))
}

#[test]
fn origins_are_kept_as_browsers_send_them() {
    assert_eq!(settings::origin("https://App.Example.com/").as_deref(), Some("https://app.example.com"));
    assert_eq!(settings::origin("https://example.com:8443").as_deref(), Some("https://example.com:8443"));
    assert_eq!(settings::origin("http://localhost:3000").as_deref(), Some("http://localhost:3000"));
    assert_eq!(settings::origin("http://shop.test").as_deref(), Some("http://shop.test"));
    for refused in [
        "http://example.com",
        "https://example.com/app",
        "https://example.com?x=1",
        "https://user@example.com",
        "https://*.example.com",
        "null",
        "example.com",
        "ftp://example.com",
    ] {
        assert_eq!(settings::origin(refused), None, "{refused}");
    }
}

/// API-30: a page in a browser writes only from a website staff list; servers, apps and the site's
/// own pages aren't asked, and reading works from anywhere.
#[laravel::test]
async fn api_30_browsers_write_only_from_websites_staff_allow(app: Application) -> laravel::Result<()> {
    allow(|_| {}).await?;
    let admin = admin().await?;
    let token = token(&admin, "Widget", &["pages:read", "pages:write"]).await?;

    draft(&app, &token, "From a server").await.assert_created();
    draft(&app, &token, "From elsewhere")
        .header("origin", "https://evil.example")
        .await
        .assert_forbidden()
        .assert_header("content-type", "application/problem+json")
        .assert_json_path(
            "detail",
            "This site doesn't let pages on https://evil.example write through the API.",
        );
    app.get("/api/v1/content/page")
        .header("authorization", bearer(&token))
        .header("origin", "https://evil.example")
        .await
        .assert_ok()
        .assert_header("access-control-allow-origin", "*");

    allow(|settings| settings.browser_origins = vec!["https://app.example.com".to_owned()]).await?;
    draft(&app, &token, "From the app")
        .header("origin", "https://app.example.com")
        .await
        .assert_created();
    draft(&app, &token, "Still not")
        .header("origin", "https://evil.example")
        .await
        .assert_forbidden();

    Ok(())
}

/// API-30: staff list websites by their address; anything else is refused, and the list is kept
/// tidy.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_30_staff_list_websites_by_their_address(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let save = |origins: serde_json::Value| {
        app.put("/admin/api").acting_as(&admin).with_session(sudo()).json(json!({
            "writing": false, "resources": [], "write_roles": ["admin"], "max_days": 30, "max_tokens": 10,
            "browser_origins": origins,
        }))
    };

    save(json!(["https://example.com/app"])).await.assert_invalid(&["browser_origins"]);
    save(json!(["*"])).await.assert_invalid(&["browser_origins"]);
    save(json!(["https://B.example.com/", "https://a.example.com", "https://b.example.com"]))
        .await
        .assert_redirect();
    let settings = ApiSettings::of_site().await?;
    assert_eq!(settings.browser_origins, ["https://a.example.com", "https://b.example.com"]);
    // Leaving the limits out keeps them.
    assert_eq!(settings.writes_per_minute, app::modules::api::settings::WRITES_PER_MINUTE);

    Ok(())
}

/// API-31: each token or app may write only so often a minute, and the site only so often from
/// all of them together; reads aren't counted.
#[laravel::test]
async fn api_31_writes_are_limited_per_token_and_per_site(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    allow(|settings| {
        settings.writes_per_minute = 2;
        settings.site_writes_per_minute = 3;
    })
    .await?;
    let admin = admin().await?;
    let first = token(&admin, "First", &["pages:read", "pages:write"]).await?;
    let second = token(&admin, "Second", &["pages:read", "pages:write"]).await?;

    draft(&app, &first, "One").await.assert_created();
    draft(&app, &first, "Two").await.assert_created();
    draft(&app, &first, "Three")
        .await
        .assert_too_many_requests()
        .assert_header("content-type", "application/problem+json")
        .assert_header_present("retry-after");
    app.get("/api/v1/content/page")
        .header("authorization", bearer(&first))
        .await
        .assert_ok();

    // The token over its limit didn't use up the site's: one write is left for the other token.
    draft(&app, &second, "Four").await.assert_created();
    draft(&app, &second, "Five").await.assert_too_many_requests();

    app.travel(61.seconds());
    draft(&app, &first, "Next minute").await.assert_created();

    Ok(())
}

/// API-32: staff see the latest writes through the API, by any token or app, from the audit log.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_32_staff_see_recent_writes_by_token_or_app(app: Application) -> laravel::Result<()> {
    allow(|_| {}).await?;
    let admin = admin().await?;
    let first = token(&admin, "Importer", &["pages:write"]).await?;
    let second = token(&admin, "Blog sync", &["pages:write"]).await?;
    draft(&app, &first, "Imported").await.assert_created();
    draft(&app, &second, "Synced").await.assert_created();
    let importer = PersonalAccessToken::first_where(PersonalAccessToken::name.eq("Importer"))
        .await?
        .unwrap();

    let source = format!("api_token:{}", importer.id);
    let entry = AuditLog::query()
        .filter(AuditLog::source.eq(source.clone()))
        .first()
        .await?
        .expect("the write is in the audit log with its token");
    assert_eq!(entry.properties.unwrap()["via"], "API (Importer)");

    let page = app.get("/admin/api").acting_as(&admin).with_session(sudo()).await;
    let inertia = page.assert_inertia();
    let writes = inertia.prop("recentWrites").and_then(|writes| writes.as_array().cloned()).unwrap();
    assert_eq!(writes.len(), 2);
    assert_eq!(writes[0]["via"], "API (Blog sync)");
    assert_eq!(writes[1]["source"], source.as_str());
    assert_eq!(writes[1]["actor"], admin.name.as_str());

    let page = app
        .get(format!("/admin/api?writes_by={source}"))
        .acting_as(&admin)
        .with_session(sudo())
        .await;
    let inertia = page.assert_inertia();
    inertia.equals("writesBy", source.as_str());
    let writes = inertia.prop("recentWrites").and_then(|writes| writes.as_array().cloned()).unwrap();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0]["via"], "API (Importer)");

    // What staff did in the admin isn't an API write.
    app.put("/admin/api")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "writing": false, "resources": [], "write_roles": ["admin"], "max_days": 30, "max_tokens": 10 }))
        .await
        .assert_redirect();
    let page = app.get("/admin/api").acting_as(&admin).with_session(sudo()).await;
    let writes = page.assert_inertia().prop("recentWrites").and_then(|writes| writes.as_array().cloned()).unwrap();
    assert_eq!(writes.len(), 2);

    // The audit log narrows to one source too.
    let user = User::find(admin.id).await?.unwrap();
    app.get(format!("/admin/audit?source={source}"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("logs.data", |logs: Vec<serde_json::Value>| logs.len() == 1);

    Ok(())
}
