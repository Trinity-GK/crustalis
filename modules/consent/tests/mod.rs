//! Third-party scripts load only after a visitor agrees in the consent banner.

use app::models::{AuditLog, Site, User};
use app::modules::consent::models::{ConsentRecord, ThirdPartyScript};
use app::testing::sudo;
use laravel::model::create;
use laravel::testing::prelude::*;

fn production_mode() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

#[laravel::test]
async fn consent_2_without_scripts_there_is_no_banner(app: Application) -> laravel::Result<()> {
    create!(ThirdPartyScript::factory() { active: false }).await?;

    app.get("/").await.assert_inertia()
        .satisfies("modules", |modules: serde_json::Value| modules.get("consent").is_none());

    Ok(())
}

#[laravel::test]
async fn consent_2_active_scripts_are_offered_to_visitors(app: Application) -> laravel::Result<()> {
    ThirdPartyScript::factory().create().await?;

    app.get("/")
        .await
        .assert_inertia()
        .has("modules.consent.version")
        .equals("modules.consent.scripts.0.url", "https://stats.example.com/script.js")
        .equals("modules.consent.scripts.0.category", "analytics");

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
    app.get("/").await.assert_inertia().has("modules.consent.version");
    app.delete(format!("/admin/scripts/{}", script.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();
    app.get("/").await.assert_inertia()
        .satisfies("modules", |modules: serde_json::Value| modules.get("consent").is_none());

    Ok(())
}

#[laravel::test]
async fn consent_9_scripts_belong_to_their_site(app: Application) -> laravel::Result<()> {
    let shop = create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    let admin = User::factory().admin().with_two_factor().create().await?;
    let script = create!(ThirdPartyScript::factory() { site_id: shop.id, name: "Shop stats" }).await?;

    app.get(format!("/admin/scripts/{}/edit", script.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_not_found();
    app.get(format!("/admin/scripts/{}/edit", script.id))
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id, "auth": sudo()["auth"] }))
        .await
        .assert_ok();
    app.get("/admin/scripts")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("scripts", 0);

    Ok(())
}

#[laravel::test(app = consent_off)]
async fn consent_10_switched_off_no_scripts_reach_the_site(app: Application) -> laravel::Result<()> {
    ThirdPartyScript::factory().create().await?;

    let response = app.get("/").await;
    let policy = response.header("content-security-policy").unwrap_or_default().to_owned();
    response
        .assert_inertia()
        .satisfies("modules", |modules: serde_json::Value| modules.get("consent").is_none());
    assert!(!policy.contains("stats.example.com"), "{policy}");
    app.post("/consent").json(json!({})).await.assert_not_found();

    Ok(())
}

fn consent_off() -> Application {
    app::testing::with_module("consent", false).create()
}

#[laravel::test]
async fn consent_tools_list_the_scripts_for_settings_managers(_app: Application) -> laravel::Result<()> {
    create!(ThirdPartyScript::factory() { connect_origins: "https://collect.example.com" }).await?;
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    let config = laravel::config();

    let listed = app::tools::call(&admin, &config, false, "consent_scripts_list", json!({})).await.unwrap();
    assert_eq!(listed["scripts"][0]["sends_data_to"], json!(["https://collect.example.com"]));

    assert!(app::tools::call(&editor, &config, false, "consent_scripts_list", json!({})).await.is_err());

    Ok(())
}
