//! Third-party scripts load only after a visitor agrees in the consent banner.

use app::models::{AuditLog, ConsentRecord, ThirdPartyScript, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn production_mode() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

fn sudo() -> serde_json::Value {
    json!({ "auth": { "password_confirmed_at": laravel::now().timestamp().as_second() } })
}

#[laravel::test]
async fn consent_2_without_scripts_there_is_no_banner(app: Application) -> laravel::Result<()> {
    create!(ThirdPartyScript::factory() { active: false }).await?;

    app.get("/").await.assert_inertia().equals("consent", json!(null));

    Ok(())
}

#[laravel::test]
async fn consent_2_active_scripts_are_offered_to_visitors(app: Application) -> laravel::Result<()> {
    ThirdPartyScript::factory().create().await?;

    app.get("/")
        .await
        .assert_inertia()
        .has("consent.version")
        .equals("consent.scripts.0.url", "https://stats.example.com/script.js")
        .equals("consent.scripts.0.category", "analytics");

    Ok(())
}

#[laravel::test(app = production_mode)]
async fn consent_3_the_policy_allows_what_scripts_report_to(app: Application) -> laravel::Result<()> {
    create!(ThirdPartyScript::factory() { connect_origins: "https://collect.example.com" }).await?;

    app.get("/").await.assert_header_contains(
        "content-security-policy",
        "https://collect.example.com https://stats.example.com;",
    );

    Ok(())
}

#[laravel::test]
async fn consent_4_choices_are_recorded_without_personal_details(app: Application) -> laravel::Result<()> {
    app.post("/consent")
        .json(json!({ "visitor": "not-a-uuid", "version": "abc" }))
        .await
        .assert_invalid(&["visitor"]);

    app.post("/consent")
        .json(json!({
            "visitor": "0b6f3c2e-1d4a-4f6b-9c1e-2a3b4c5d6e7f",
            "analytics": true,
            "version": "abc",
        }))
        .await
        .assert_ok();

    let record = ConsentRecord::query().first().await?.expect("the choice was recorded");
    assert_eq!((record.analytics, record.marketing), (true, false));

    Ok(())
}

#[laravel::test]
async fn consent_5_settings_admins_manage_scripts(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/scripts").acting_as(&editor).await.assert_forbidden();

    for (field, address, origins) in [
        ("address", "http://stats.example.com/script.js", ""),
        ("address", "https://10.0.0.5/script.js", ""),
        (
            "connect_origins",
            "https://stats.example.com/script.js",
            "https://collect.example.com/path",
        ),
        (
            "connect_origins",
            "https://stats.example.com/script.js",
            "http://collect.example.com",
        ),
    ] {
        app.post("/admin/scripts")
            .acting_as(&admin)
            .with_session(sudo())
            .json(
                json!({ "name": "Analytics", "address": address, "category": "analytics", "connect_origins": origins }),
            )
            .await
            .assert_invalid(&[field]);
    }

    app.post("/admin/scripts")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({
            "name": "Analytics",
            "address": "https://stats.example.com/script.js",
            "category": "analytics",
            "connect_origins": "https://collect.example.com/\nhttps://more.example.com",
        }))
        .await
        .assert_redirect();

    let script = ThirdPartyScript::query().first().await?.expect("the script was added");
    assert_eq!(
        script.connect_origins,
        "https://collect.example.com https://more.example.com"
    );
    assert!(
        AuditLog::first_where(AuditLog::event.eq("script.created"))
            .await?
            .is_some()
    );

    // The list is cached for the site; changing it shows at once.
    app.get("/").await.assert_inertia().has("consent.version");
    app.delete(format!("/admin/scripts/{}", script.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();
    app.get("/").await.assert_inertia().equals("consent", json!(null));

    Ok(())
}
