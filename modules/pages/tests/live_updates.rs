//! Live updates: who may listen where, what gets broadcast, and how browsers learn to connect.

use app::events::{ContentChanged, PageSaved};
use app::models::{Page, User};
use laravel::broadcast;
use laravel::testing::prelude::*;

fn edits(title: &str) -> serde_json::Value {
    json!({ "title": title, "slug": "about", "excerpt": "", "body": "Body", "status": "draft" })
}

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
