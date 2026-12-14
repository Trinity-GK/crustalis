//! Comment moderation over the API (`src/comments.rs`): the comments module's own queue and
//! moderation, while that module is on.

use laravel::testing::prelude::*;

#[cfg(module = "comments")]
use app::models::AuditLog;
#[cfg(module = "comments")]
use app::modules::comments::models::Comment;
#[cfg(module = "comments")]
use cms_module_pages::models::Page;
#[cfg(module = "comments")]
use laravel::model::create;

use super::content::{admin, allow_writing, bearer, token};

/// API-19: the queue lists waiting comments with their counts, and moderating one is the same as
/// in Admin → Comments, audit entry included.
#[cfg(module = "comments")]
#[laravel::test]
async fn api_19_comments_are_moderated_like_in_the_admin(app: Application) -> laravel::Result<()> {
    allow_writing(&["comments"], &[]).await?;
    let admin = admin().await?;
    let token = token(&admin, "Moderator", &["comments:moderate"]).await?;
    let post = create!(Page::factory().post() { slug: "hello" }).await?;
    let waiting = create!(Comment::factory() { page_id: post.id, status: "pending", name: "Ada" }).await?;
    create!(Comment::factory() { page_id: post.id, status: "spam" }).await?;

    let queue = app
        .get("/api/v1/comments")
        .header("authorization", bearer(&token))
        .await
        .assert_ok()
        .assert_json_path("status", "pending")
        .json();
    let items = queue["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["id"], waiting.id);
    app.get("/api/v1/comments?status=spam")
        .header("authorization", bearer(&token))
        .await
        .assert_ok()
        .assert_json_path("status", "spam");

    app.patch(format!("/api/v1/comments/{}", waiting.id))
        .header("authorization", bearer(&token))
        .json(serde_json::json!({ "status": "approved" }))
        .await
        .assert_ok()
        .assert_json_path("status", "approved");
    let approved = Comment::find(waiting.id).await?.unwrap();
    assert_eq!(approved.status, "approved");
    assert!(approved.approved_at.is_some());

    let entry = AuditLog::query()
        .filter(AuditLog::event.eq("comment.approved"))
        .first()
        .await?
        .expect("an audit entry");
    assert_eq!(entry.actor_id, Some(admin.id));
    assert_eq!(entry.properties.unwrap()["via"], "API (Moderator)");

    for body in [serde_json::json!({ "status": "deleted" }), serde_json::json!({})] {
        app.patch(format!("/api/v1/comments/{}", waiting.id))
            .header("authorization", bearer(&token))
            .json(&body)
            .await
            .assert_unprocessable();
    }
    app.patch("/api/v1/comments/999999")
        .header("authorization", bearer(&token))
        .json(serde_json::json!({ "status": "spam" }))
        .await
        .assert_not_found();

    Ok(())
}

/// API-19: moderating needs the scope and the site allowing comments to be written.
#[cfg(module = "comments")]
#[laravel::test]
async fn api_19_moderation_needs_the_scope_and_the_setting(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let moderator = token(&admin, "Moderator", &["comments:moderate"]).await?;
    let reader = token(&admin, "Reader", &["pages:read"]).await?;

    app.get("/api/v1/comments")
        .header("authorization", bearer(&moderator))
        .await
        .assert_forbidden()
        .assert_json_path("detail", "This site doesn't allow writing comments through the API.");

    allow_writing(&["comments"], &[]).await?;
    app.get("/api/v1/comments")
        .header("authorization", bearer(&reader))
        .await
        .assert_forbidden();
    app.get("/api/v1/comments")
        .header("authorization", bearer(&moderator))
        .await
        .assert_ok();

    Ok(())
}

fn without_comments() -> Application {
    app::testing::with_module("comments", false).create()
}

/// Without the comments module there's no queue to moderate and no scope to ask for.
#[laravel::test(app = without_comments)]
async fn without_comments_there_is_nothing_to_moderate(app: Application) -> laravel::Result<()> {
    allow_writing(&["comments"], &[]).await?;
    let admin = admin().await?;
    let token = token(&admin, "Moderator", &["comments:moderate"]).await?;

    app.get("/api/v1/comments")
        .header("authorization", bearer(&token))
        .await
        .assert_not_found();
    app.patch("/api/v1/comments/1")
        .header("authorization", bearer(&token))
        .json(serde_json::json!({ "status": "spam" }))
        .await
        .assert_not_found();
    assert!(app::modules::api::scopes::find("comments:moderate").is_none());

    Ok(())
}
