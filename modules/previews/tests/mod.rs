//! Shareable preview links: a draft anyone with the link may see until it expires or is revoked.

use app::models::{AuditLog, User};
use cms_module_pages::models::Page;
use app::modules::previews::models::{PagePreview};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

#[laravel::test]
async fn preview_1_staff_create_and_revoke_links(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let draft = create!(Page::factory() { slug: "plans", title: "Secret plans" }).await?;

    for days in [0, 2, 365] {
        app.post(format!("/admin/pages/{}/previews", draft.id))
            .acting_as(&editor)
            .json(json!({ "days": days }))
            .await
            .assert_invalid(&["days"]);
    }

    app.post(format!("/admin/pages/{}/previews", draft.id))
        .acting_as(&editor)
        .json(json!({ "days": 7 }))
        .await
        .assert_redirect();
    let preview = PagePreview::first_where(PagePreview::page_id.eq(draft.id))
        .await?
        .unwrap();
    assert_eq!(preview.created_by, Some(editor.id));

    // The editor's panel (PageHooks::editor_panel) lists it, with who made it.
    app.get(format!("/admin/pages/{}/edit", draft.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("panels.previews.previews", 1)
        .equals("panels.previews.previews.0.createdBy", editor.name.as_str());

    app.delete(format!("/admin/pages/{}/previews/{}", draft.id, preview.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(PagePreview::find(preview.id).await?.is_none());

    let events: Vec<String> = AuditLog::query()
        .filter(AuditLog::subject_id.eq(draft.id as i64))
        .pluck(AuditLog::event)
        .await?;
    assert!(events.contains(&"preview.created".to_owned()));
    assert!(events.contains(&"preview.revoked".to_owned()));

    // Visitors can't make links.
    let visitor = User::factory().create().await?;
    app.post(format!("/admin/pages/{}/previews", draft.id))
        .acting_as(&visitor)
        .json(json!({ "days": 1 }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn preview_2_a_valid_link_shows_the_draft_to_anyone(app: Application) -> laravel::Result<()> {
    let draft = create!(Page::factory() { slug: "plans", title: "Secret plans", body: "Launch on Friday." }).await?;
    let (_, token) = PagePreview::issue(draft.id, 1, 1).await?;

    let response = app.get(format!("/preview/{token}")).await;
    response
        .assert_ok()
        .assert_see("Launch on Friday.")
        .assert_head()
        .has("robots");
    assert_eq!(response.header("cache-control"), Some("no-store, private"));
    response.assert_inertia().equals("preview", true);

    // Edits show straight away: nothing is cached.
    let mut page = draft.clone();
    update!(page {
        body: "Launch on Monday."
    })
    .await?;
    app.get(format!("/preview/{token}"))
        .await
        .assert_see("Launch on Monday.");

    // Never in the sitemap, and the page itself is still hidden.
    app.get("/sitemap.xml").await.assert_dont_see("plans");
    app.get("/pages/plans").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn preview_3_expired_revoked_and_tampered_links_are_404(app: Application) -> laravel::Result<()> {
    let draft = create!(Page::factory() { slug: "plans" }).await?;

    let (mut expired, expired_token) = PagePreview::issue(draft.id, 1, 1).await?;
    update!(expired {
        expires_at: laravel::now().timestamp()
    })
    .await?;
    app.get(format!("/preview/{expired_token}")).await.assert_not_found();

    let (revoked, revoked_token) = PagePreview::issue(draft.id, 1, 1).await?;
    revoked.delete().await?;
    app.get(format!("/preview/{revoked_token}")).await.assert_not_found();

    let (_, token) = PagePreview::issue(draft.id, 1, 1).await?;
    let mut tampered = token.clone();
    tampered.replace_range(0..1, if token.starts_with('a') { "b" } else { "a" });
    app.get(format!("/preview/{tampered}")).await.assert_not_found();
    app.get(format!("/preview/{}", &token[..47])).await.assert_not_found();
    app.get(format!("/preview/{draft_id}", draft_id = draft.id))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn preview_4_a_link_shows_only_its_own_page(app: Application) -> laravel::Result<()> {
    let shared = create!(Page::factory() { slug: "shared", body: "Shared draft." }).await?;
    let other = create!(Page::factory() { slug: "other", parent_id: shared.id, body: "Other draft." }).await?;
    let (_, token) = PagePreview::issue(shared.id, 1, 1).await?;

    app.get(format!("/preview/{token}"))
        .await
        .assert_ok()
        .assert_dont_see("Other draft.");
    app.get(format!("/preview/{token}/../{}", other.id))
        .await
        .assert_not_found();
    app.get("/pages/shared/other").await.assert_not_found();

    // A trashed page's links stop working.
    let mut trashed = shared.clone();
    update!(trashed {
        deleted_at: laravel::now().timestamp()
    })
    .await?;
    app.get(format!("/preview/{token}")).await.assert_not_found();

    Ok(())
}

fn switched_off() -> Application {
    app::testing::with_module("previews", false).create()
}

#[laravel::test(app = switched_off)]
async fn previews_switched_off_serve_nothing(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let page = Page::factory().create().await?;

    let (_, token) = PagePreview::issue(page.id, admin.id, 7).await?;

    app.get(format!("/preview/{token}")).await.assert_not_found();
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("panels.previews");

    Ok(())
}

/// A deleted account's links stop working with it.
#[cfg(module = "accounts")]
#[laravel::test]
async fn preview_links_go_with_the_account_that_made_them(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let maker = editor().await?;
    let draft = create!(Page::factory() { slug: "secret" }).await?;
    let (_, token) = PagePreview::issue(draft.id, maker.id, 1).await?;

    app.delete(format!("/admin/users/{}", maker.id))
        .acting_as(&admin)
        .with_session(app::testing::sudo())
        .await
        .assert_redirect();

    app.get(format!("/preview/{token}")).await.assert_not_found();

    Ok(())
}

/// The assistant shares a draft as the panel does: the page's policy, the same lifetimes, the audit.
#[laravel::test]
async fn preview_tools_share_a_draft(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let draft = create!(Page::factory() { slug: "plans", title: "Secret plans", body: "Launch on Friday." }).await?;

    let staff = app::testing::staff_with(&["admin.access"]).await?;
    let refused = app::tools::call(&staff, &config, true, "preview_link_create", json!({ "id": draft.id, "days": 7 }))
        .await
        .unwrap_err();
    assert!(refused.contains("allowed"), "{refused}");

    let editor = editor().await?;
    let refused = app::tools::call(&editor, &config, true, "preview_link_create", json!({ "id": draft.id, "days": 2 }))
        .await
        .unwrap_err();
    assert!(refused.starts_with("That wasn't saved. days:"), "{refused}");

    let shared = app::tools::call(&editor, &config, true, "preview_link_create", json!({ "id": draft.id, "days": 7 }))
        .await
        .unwrap();
    let url = shared["url"].as_str().unwrap();
    let token = url.rsplit('/').next().unwrap();
    assert_eq!(PagePreview::open(token).await?.map(|preview| preview.page_id), Some(draft.id));
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "preview.created", "subject_id": draft.id, "actor_id": editor.id }),
    )
    .await;

    app.get(format!("/preview/{token}")).await.assert_ok().assert_see("Launch on Friday.");

    Ok(())
}
