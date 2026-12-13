//! Live updates: who may listen where, what gets broadcast, and how browsers learn to connect.

use app::models::User;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

fn with_reverb() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "cms"),
            ("REVERB_APP_KEY", "public-key"),
            ("REVERB_APP_SECRET", "server-secret"),
            ("REVERB_HOST", "reverb"),
            ("REVERB_PORT", "8080"),
            ("REVERB_PUBLIC_URL", "wss://ws.example.com"),
        ])
        .create()
}

fn with_reverb_in_production_mode() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_DEBUG", "false"),
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "cms"),
            ("REVERB_APP_KEY", "public-key"),
            ("REVERB_APP_SECRET", "server-secret"),
            ("REVERB_PUBLIC_URL", "wss://ws.example.com"),
        ])
        .create()
}

async fn subscribe(app: &Application, user: Option<&User>, channel: &str) -> TestResponse {
    let request = app
        .post("/broadcasting/auth")
        .form([("socket_id", "3.97"), ("channel_name", channel)]);

    match user {
        Some(user) => request.acting_as(user).await,
        None => request.await,
    }
}

// --- Channels ------------------------------------------------------------------------------------

#[laravel::test(app = with_reverb)]
async fn live_1_only_staff_hear_content_changes(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    subscribe(&app, Some(&editor), "private-staff").await.assert_ok();
    subscribe(&app, Some(&customer), "private-staff")
        .await
        .assert_forbidden();
    subscribe(&app, None, "private-staff").await.assert_forbidden();

    Ok(())
}

// --- Broadcasts ----------------------------------------------------------------------------------

// --- Browser setup -------------------------------------------------------------------------------

#[laravel::test]
async fn live_3_pages_are_not_live_without_a_websocket_server(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("realtime", serde_json::Value::Null);

    Ok(())
}

#[laravel::test(app = with_reverb)]
async fn live_3_browsers_get_the_public_address_and_key_but_never_the_secret(app: Application) -> laravel::Result<()> {
    let response = app.get("/login").await;

    response.assert_inertia().equals(
        "realtime",
        json!({ "key": "public-key", "host": "ws.example.com", "port": 443, "tls": true }),
    );
    assert!(!response.text().contains("server-secret"));

    Ok(())
}

#[laravel::test(app = with_reverb_in_production_mode)]
async fn live_3_the_content_security_policy_allows_the_websocket(app: Application) {
    app.get("/login").await.assert_header_contains(
        "content-security-policy",
        "connect-src 'self' wss://ws.example.com:443;",
    );
}

#[laravel::test(app = with_reverb)]
async fn live_1_staff_without_required_2fa_hear_nothing_yet(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    subscribe(&app, Some(&editor), "private-staff").await.assert_forbidden();

    Ok(())
}
