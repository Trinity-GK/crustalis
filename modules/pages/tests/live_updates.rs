//! Live updates: who may listen where, what gets broadcast, and how browsers learn to connect.

// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use app::events::{ContentChanged, PageSaved};
use app::models::User;
use cms_module_pages::models::Page;
use laravel::broadcast;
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

async fn subscribe(app: &Application, user: Option<&User>, channel: &str) -> TestResponse {
    let request = app
        .post("/broadcasting/auth")
        .form([("socket_id", "3.97"), ("channel_name", channel)]);

    match user {
        Some(user) => request.acting_as(user).await,
        None => request.await,
    }
}

fn edits(title: &str) -> serde_json::Value {
    json!({ "title": title, "slug": "about", "excerpt": "", "body": "Body", "status": "draft" })
}

#[cfg(module = "admin")]
#[laravel::test]
async fn live_2_saving_a_page_tells_staff_and_the_other_editors(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let page = Page::factory().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .header("X-Socket-ID", "1234.5678")
        .json(edits("New title"))
        .await
        .assert_redirect();

    broadcasts.assert_broadcasted_where::<ContentChanged>(|event| {
        event.channels == ["private-staff"] && event.payload == json!({})
    });
    broadcasts.assert_broadcasted_where::<PageSaved>(|event| {
        event.channels == [format!("presence-pages.{}", page.id)]
            && event.payload["by"] == editor.name.as_str()
            && event.payload["proposed"] == false
            && event.socket.as_deref() == Some("1234.5678")
            && !event.queued
    });

    Ok(())
}

#[laravel::test(app = with_reverb)]
async fn live_1_only_people_who_may_edit_a_page_join_its_editor(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;
    let channel = format!("presence-pages.{}", page.id);

    subscribe(&app, Some(&editor), &channel)
        .await
        .assert_ok()
        .assert_json_path_where("channel_data", |data: String| {
            data.contains(&format!("\"name\":\"{}\"", editor.name)) && !data.contains(&editor.email)
        });
    subscribe(&app, Some(&customer), &channel).await.assert_forbidden();
    subscribe(&app, None, &channel).await.assert_forbidden();
    // Staff who still owe the required 2FA wait too.
    let unconfirmed = User::factory().editor().create().await?;
    subscribe(&app, Some(&unconfirmed), &channel).await.assert_forbidden();
    subscribe(&app, Some(&editor), "presence-pages.999999")
        .await
        .assert_forbidden();
    subscribe(&app, Some(&editor), "private-anything-else")
        .await
        .assert_forbidden();

    Ok(())
}
