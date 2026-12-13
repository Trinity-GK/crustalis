//! Outgoing webhooks: managed in the admin, told about content changes, signed, and never sent to
//! private addresses.

use app::models::{AuditLog, User};
use cms_module_pages::models::Page;
use app::modules::webhooks::delivery::{self as webhooks, DeliverWebhook};
use app::modules::webhooks::models::Webhook;
use app::testing::sudo;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn hook_3_settings_admins_manage_webhooks(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/webhooks").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/webhooks")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/webhooks/Index");

    for address in [
        "http://hooks.example.com",
        "https://10.0.0.5/hook",
        "https://localhost/hook",
    ] {
        app.post("/admin/webhooks")
            .acting_as(&admin)
            .with_session(sudo())
            .json(json!({ "name": "Search", "address": address }))
            .await
            .assert_invalid(&["address"]);
    }

    app.post("/admin/webhooks")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "name": "Search", "address": "https://hooks.example.com/cms" }))
        .await
        .assert_redirect();

    let webhook = Webhook::query().first().await?.expect("the webhook was added");
    assert_eq!(
        (webhook.url.as_str(), webhook.active),
        ("https://hooks.example.com/cms", true)
    );
    assert!(webhook.secret.starts_with("whsec_"));
    assert!(
        AuditLog::first_where(AuditLog::event.eq("webhook.created"))
            .await?
            .is_some()
    );

    // The secret is shown to the admin on the edit screen, and only there.
    let old_secret = webhook.secret.to_string();
    app.get(format!("/admin/webhooks/{}/edit", webhook.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("secret", old_secret.as_str());
    app.get("/admin/webhooks")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("webhooks.0.secret");

    app.put(format!("/admin/webhooks/{}", webhook.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "name": "Search", "address": "https://hooks.example.com/cms", "active": false, "new_secret": true }))
        .await
        .assert_redirect();

    let webhook = webhook.fresh().await?.unwrap();
    assert!(!webhook.active);
    assert_ne!(webhook.secret.to_string(), old_secret);

    Ok(())
}

#[laravel::test]
async fn hook_4_content_changes_are_sent_signed(_app: Application) -> laravel::Result<()> {
    let webhook = create!(Webhook::factory() { url: "https://hooks.example.com/cms" }).await?;
    let secret = webhook.secret.to_string();
    let http = client::fake().with("hooks.example.com/*", 200);

    let page = create!(Page::factory().published() { title: "Hello", slug: "hello" }).await?;

    http.assert_sent(|request| {
        let body = String::from_utf8_lossy(request.body()).into_owned();
        let header = request.header(webhooks::SIGNATURE_HEADER).unwrap_or_default();
        let timestamp: i64 = header
            .strip_prefix("t=")
            .and_then(|rest| rest.split(',').next())
            .and_then(|t| t.parse().ok())
            .unwrap_or_default();

        request.url() == "https://hooks.example.com/cms"
            && request.has_header(webhooks::EVENT_HEADER, "page.created")
            && request.data()["event"] == "page.created"
            && request.data()["data"]["page"]["id"] == page.id
            && request.data()["data"]["page"]["live"] == true
            && header == webhooks::signature(&secret, timestamp, &body)
    });

    let webhook = webhook.fresh().await?.unwrap();
    assert_eq!(webhook.last_status.as_deref(), Some("200"));

    Ok(())
}

#[laravel::test]
async fn hook_5_paused_webhooks_get_nothing(_app: Application) -> laravel::Result<()> {
    create!(Webhook::factory() { active: false }).await?;
    let http = client::fake();

    Page::factory().published().create().await?;

    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test]
async fn hook_6_failures_are_retried_and_private_addresses_never_reached(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("hooks.example.com/*", 500);

    let webhook = create!(Webhook::factory() { url: "https://hooks.example.com/cms" }).await?;
    app.job(DeliverWebhook {
        webhook: webhook.clone(),
        event: "ping".into(),
        body: "{}".into(),
    })
    .await
    .assert_failed();
    assert_eq!(webhook.fresh().await?.unwrap().last_status.as_deref(), Some("500"));

    // An address changed in the database behind the form's back is still refused.
    let internal = create!(Webhook::factory() { url: "https://169.254.169.254/latest" }).await?;
    app.job(DeliverWebhook {
        webhook: internal,
        event: "ping".into(),
        body: "{}".into(),
    })
    .await
    .assert_failed();

    http.assert_not_sent(|request| request.url().contains("169.254"));
    Ok(())
}

#[test]
fn hook_2_signatures_cover_the_timestamp_and_body() {
    let signature = webhooks::signature("whsec_test", 1_700_000_000, r#"{"event":"page.updated"}"#);

    assert!(signature.starts_with("t=1700000000,v1="));
    assert_eq!(signature.len(), "t=1700000000,v1=".len() + 64);
    assert_ne!(
        signature,
        webhooks::signature("whsec_test", 1_700_000_001, r#"{"event":"page.updated"}"#)
    );
    assert_ne!(
        signature,
        webhooks::signature("whsec_other", 1_700_000_000, r#"{"event":"page.updated"}"#)
    );
}

fn switched_off() -> Application {
    app::testing::with_module("webhooks", false).create()
}

#[laravel::test(app = switched_off)]
async fn webhooks_switched_off_send_nothing(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    create!(Webhook::factory() { url: "https://hooks.example.com/cms" }).await?;
    let queue = laravel::queue::fake();

    Page::factory().create().await?;

    queue.assert_nothing_pushed();
    app.get("/admin/webhooks").acting_as(&admin).await.assert_not_found();

    Ok(())
}

/// The assistant sees the webhooks and how their deliveries went, never their secrets.
#[laravel::test]
async fn hook_tools_list_webhooks_without_secrets(_app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let webhook = create!(Webhook::factory() { last_status: Some("500".to_owned()) }).await?;

    let editor = User::factory().editor().with_two_factor().create().await?;
    assert!(
        app::tools::call(&editor, &config, false, "webhooks_list", json!({}))
            .await
            .is_err()
    );

    let admin = User::factory().admin().with_two_factor().create().await?;
    let listed = app::tools::call(&admin, &config, false, "webhooks_list", json!({}))
        .await
        .unwrap();
    assert_eq!(listed["webhooks"][0]["url"], webhook.url);
    assert_eq!(listed["webhooks"][0]["last_status"], "500");
    assert!(!listed.to_string().contains(&webhook.secret.to_string()));

    Ok(())
}

#[laravel::test]
async fn hook_7_webhooks_hear_only_their_sites_pages(_app: Application) -> laravel::Result<()> {
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    create!(Webhook::factory() { site_id: shop.id, url: "https://shop-hooks.example.com/cms" }).await?;
    create!(Webhook::factory() { url: "https://main-hooks.example.com/cms" }).await?;
    let http = client::fake().with("*", 200);

    create!(Page::factory().published() { title: "Shop news", slug: "shop-news", site_id: shop.id }).await?;

    http.assert_sent(|request| request.url() == "https://shop-hooks.example.com/cms");
    http.assert_not_sent(|request| request.url() == "https://main-hooks.example.com/cms");

    Ok(())
}
