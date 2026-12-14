// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use app::models::{Role, User};
use cms_module_pages::models::{Page, PageRevision};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn role(key: &str, permissions: &str) -> laravel::Result<Role> {
    create!(Role {
        key,
        name: key,
        permissions,
    })
    .await
}

#[cfg(module = "admin")]
#[laravel::test]
async fn audit_2_admin_changes_are_recorded(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .form([
            ("title", "About"),
            ("slug", "about"),
            ("body", "Hi"),
            ("status", "draft"),
        ])
        .await
        .assert_redirect();

    app.assert_database_has(
        "audit_logs",
        json!({ "event": "page.created", "actor_id": editor.id, "subject_type": "page" }),
    )
    .await;

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn perm_1_writers_can_draft_but_not_publish(app: Application) -> laravel::Result<()> {
    role("writer", r#"["admin.access","pages.view","pages.create","pages.edit"]"#).await?;
    let writer = User::factory().role("writer").with_two_factor().create().await?;

    app.post("/admin/pages")
        .acting_as(&writer)
        .form([
            ("title", "News"),
            ("slug", "news"),
            ("body", "Hi"),
            ("status", "published"),
        ])
        .await
        .assert_invalid(&["status"]);

    app.post("/admin/pages")
        .acting_as(&writer)
        .form([("title", "News"), ("slug", "news"), ("body", "Hi"), ("status", "draft")])
        .await
        .assert_redirect();

    app.get("/admin/media").acting_as(&writer).await.assert_forbidden();
    app.get("/admin/settings").acting_as(&writer).await.assert_forbidden();

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_8_deleting_moves_pages_to_a_trash(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let page = Page::factory().published().create().await?;

    app.delete(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect();

    app.get(format!("/pages/{}", page.slug)).await.assert_not_found();
    assert!(page.fresh().await?.unwrap().is_trashed());

    app.put(format!("/admin/pages/trash/{}", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    app.get(format!("/pages/{}", page.slug)).await.assert_ok();

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_9_every_save_keeps_a_restorable_revision(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let page = create!(Page::factory() { title: "First title", body: "First body" }).await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .form([
            ("title", "Second title"),
            ("slug", page.slug.as_str()),
            ("body", "Second body"),
            ("status", "draft"),
        ])
        .await
        .assert_redirect();

    let revision = PageRevision::first_where(PageRevision::page_id.eq(page.id))
        .await?
        .unwrap();
    assert_eq!(revision.title, "First title");

    app.put(format!("/admin/pages/{}/revisions/{}", page.id, revision.id))
        .acting_as(&editor)
        .await
        .assert_redirect();

    let page = page.fresh().await?.unwrap();
    assert_eq!((page.title.as_str(), page.body.as_str()), ("First title", "First body"));
    assert_eq!(
        PageRevision::query()
            .filter(PageRevision::page_id.eq(page.id))
            .count()
            .await?,
        2,
        "restoring keeps the version it replaced"
    );

    Ok(())
}

#[laravel::test]
async fn page_8_the_trash_empties_itself_after_30_days(app: Application) -> laravel::Result<()> {
    let old = Page::factory().trashed().create().await?;
    app.travel(31.days());
    let recent = Page::factory().trashed().create().await?;

    app.command("pages:prune").await.assert_successful();

    assert!(old.fresh().await?.is_none());
    assert!(recent.fresh().await?.is_some());

    Ok(())
}
