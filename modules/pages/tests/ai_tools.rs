//! The pages module's AI tools for the editorial workflow (`src/tools/editorial.rs`): translations,
//! revisions, approvals, the trash and tags, through the same rules as the admin screens.

use app::models::{Role, User};
use cms_module_pages::models::{Page, PageChange};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

async fn writer() -> laravel::Result<User> {
    create!(Role {
        key: "writer",
        name: "Writer",
        permissions: r#"["admin.access","pages.view","pages.create","pages.edit"]"#,
    })
    .await?;
    User::factory().role("writer").with_two_factor().create().await
}

async fn call(user: &User, name: &str, args: Value) -> Result<Value, String> {
    app::tools::call(user, &laravel::config(), true, name, args).await
}

#[laravel::test]
async fn ai_1_an_assistant_translates_restores_and_untrashes(_app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let translation = |version: Option<Value>| {
        let mut args = json!({ "id": page.id, "locale": "ja", "title": "概要", "slug": "gaiyou", "body": "本文" });
        if let Some(version) = version {
            args["version"] = version;
        }
        args
    };

    let saved = call(&editor, "content_translate", translation(None)).await.unwrap();
    assert_eq!(saved["result"], "saved");

    // Replacing it needs the version content_get gives, so a newer translation isn't overwritten.
    let refused = call(&editor, "content_translate", translation(None)).await.unwrap_err();
    assert!(refused.starts_with("That wasn't saved. version:"), "{refused}");
    let item = call(&editor, "content_get", json!({ "id": page.id })).await.unwrap();
    let version = item["translations"][0]["version"].clone();
    call(&editor, "content_translate", translation(Some(version)))
        .await
        .unwrap();

    // The original language isn't a translation.
    let mut original = translation(None);
    original["locale"] = json!("en");
    assert!(call(&editor, "content_translate", original).await.is_err());

    let history = call(&editor, "content_revisions", json!({ "id": page.id, "locale": "ja" }))
        .await
        .unwrap();
    assert_eq!(history["revisions"].as_array().unwrap().len(), 1);

    call(&editor, "content_update", json!({ "id": page.id, "title": "Renamed" }))
        .await
        .unwrap();
    let history = call(&editor, "content_revisions", json!({ "id": page.id }))
        .await
        .unwrap();
    let revision_id = history["revisions"][0]["revision_id"].clone();
    let restored = call(
        &editor,
        "content_restore",
        json!({ "id": page.id, "revision_id": revision_id }),
    )
    .await
    .unwrap();
    assert_eq!(restored["result"], "restored");
    assert_eq!(Page::find(page.id).await?.unwrap().title, "About");

    call(&editor, "content_trash", json!({ "id": page.id })).await.unwrap();
    let trash = call(&editor, "trash_list", json!({})).await.unwrap();
    assert_eq!(trash["items"][0]["id"], page.id);
    call(&editor, "trash_restore", json!({ "id": page.id })).await.unwrap();
    assert!(!Page::find(page.id).await?.unwrap().is_trashed());

    Ok(())
}

#[laravel::test]
async fn ai_2_waiting_changes_are_reviewed_by_publishers(_app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let editor = editor().await?;
    let page = create!(Page::factory().published() { title: "Live", slug: "live" }).await?;

    let proposed = call(&writer, "content_update", json!({ "id": page.id, "title": "Proposed" }))
        .await
        .unwrap();
    assert!(proposed["result"].as_str().unwrap().starts_with("sent for approval"));

    let mine = call(&writer, "changes_list", json!({})).await.unwrap();
    assert_eq!(mine["changes"][0]["proposed_title"], "Proposed");
    let queue = call(&editor, "changes_list", json!({})).await.unwrap();
    let id = queue["changes"][0]["id"].clone();

    let change = call(&editor, "changes_get", json!({ "id": id })).await.unwrap();
    assert_eq!(change["proposed"]["title"], "Proposed");
    assert_eq!(change["live"]["title"], "Live");

    let refused = call(&writer, "changes_review", json!({ "id": id, "decision": "approve" }))
        .await
        .unwrap_err();
    assert_eq!(refused, "You aren't allowed to do that.");

    call(&editor, "changes_review", json!({ "id": id, "decision": "approve" }))
        .await
        .unwrap();
    assert_eq!(Page::find(page.id).await?.unwrap().title, "Proposed");

    call(
        &writer,
        "content_update",
        json!({ "id": page.id, "title": "Second try" }),
    )
    .await
    .unwrap();
    let id = PageChange::first_where(PageChange::page_id.eq(page.id))
        .await?
        .unwrap()
        .id;
    let rejected = call(&editor, "changes_review", json!({ "id": id, "decision": "reject" }))
        .await
        .unwrap();
    assert_eq!(rejected["result"], "rejected; the author was told");
    assert_eq!(PageChange::query().count().await?, 0);
    assert_eq!(Page::find(page.id).await?.unwrap().title, "Proposed");

    // Someone else's waiting changes are only a publisher's to read.
    call(&writer, "content_update", json!({ "id": page.id, "title": "Third" }))
        .await
        .unwrap();
    let other = User::factory().role("writer").with_two_factor().create().await?;
    let id = PageChange::first_where(PageChange::page_id.eq(page.id))
        .await?
        .unwrap()
        .id;
    assert!(call(&other, "changes_get", json!({ "id": id })).await.is_err());
    assert_eq!(
        call(&other, "changes_list", json!({})).await.unwrap()["changes"],
        json!([])
    );

    Ok(())
}

#[laravel::test]
async fn ai_3_tags_are_listed_most_used_first(_app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    for (title, tags) in [("One", json!(["Rust", "News"])), ("Two", json!(["Rust"]))] {
        call(
            &editor,
            "content_create",
            json!({ "title": title, "body": "x", "tags": tags }),
        )
        .await
        .unwrap();
    }

    let tags = call(&editor, "tags_list", json!({})).await.unwrap();
    assert_eq!(tags["tags"][0], json!({ "name": "Rust", "slug": "rust", "used_by": 2 }));
    assert_eq!(tags["tags"][1]["name"], "News");

    let found = call(&editor, "tags_list", json!({ "search": "new" })).await.unwrap();
    assert_eq!(found["tags"].as_array().unwrap().len(), 1);

    Ok(())
}
