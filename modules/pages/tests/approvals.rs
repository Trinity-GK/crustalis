//! Changes to live pages by people who can't publish wait for a publisher's approval.

use app::models::{Role, User};
use cms_module_pages::models::{Page, PageChange, PageRevision, PageTranslation};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn writer() -> laravel::Result<User> {
    create!(Role {
        key: "writer",
        name: "Writer",
        permissions: r#"["admin.access","pages.view","pages.create","pages.edit"]"#,
    })
    .await?;

    User::factory().role("writer").with_two_factor().create().await
}

async fn publisher() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

fn edits(title: &str, slug: &str) -> serde_json::Value {
    json!({ "title": title, "slug": slug, "excerpt": "", "body": "New body", "status": "published" })
}

async fn change_for(page: &Page) -> laravel::Result<Option<PageChange>> {
    PageChange::first_where(PageChange::page_id.eq(page.id)).await
}

#[laravel::test]
async fn page_12_writers_edits_to_live_pages_wait_for_approval(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let page = create!(Page::factory().published() { title: "Live title", slug: "live" }).await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&writer)
        .json(edits("Proposed title", "live"))
        .await
        .assert_redirect();

    assert_eq!(Page::find(page.id).await?.unwrap().title, "Live title");
    let change = change_for(&page).await?.expect("the edits are waiting");
    assert_eq!(change.title, "Proposed title");
    assert_eq!(change.user_id, Some(writer.id));

    app.get("/pages/live")
        .await
        .assert_inertia()
        .equals("page.title", "Live title");

    // Saving again replaces the waiting changes rather than piling them up...
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&writer)
        .json(edits("Second try", "live"))
        .await
        .assert_redirect();
    assert_eq!(PageChange::query().count().await?, 1);
    assert_eq!(change_for(&page).await?.unwrap().title, "Second try");

    Ok(())
}

#[laravel::test]
async fn page_12_writers_still_edit_drafts_directly(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let draft = Page::factory().create().await?;

    app.put(format!("/admin/pages/{}", draft.id))
        .acting_as(&writer)
        .json(json!({ "title": "Draft edit", "slug": draft.slug, "body": "x", "status": "draft" }))
        .await
        .assert_redirect();

    assert_eq!(Page::find(draft.id).await?.unwrap().title, "Draft edit");
    assert!(change_for(&draft).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn page_12_translations_and_restores_wait_too(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let page = create!(Page::factory().published() { title: "Live", slug: "live" }).await?;
    let revision = PageRevision::snapshot(&page, None).await?;

    app.put(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&writer)
        .form([("title", "ようこそ"), ("slug", "youkoso"), ("body", "本文")])
        .await
        .assert_redirect();
    app.get("/ja/pages/youkoso").await.assert_not_found();
    assert!(PageChange::first_where(PageChange::locale.eq("ja")).await?.is_some());

    app.put(format!("/admin/pages/{}/revisions/{}", page.id, revision.id))
        .acting_as(&writer)
        .await
        .assert_redirect();
    assert!(PageChange::first_where(PageChange::locale.eq("")).await?.is_some());

    // Taking a live translation down is a live change as well.
    create!(PageTranslation {
        page_id: page.id,
        locale: "ja",
        title: "公開中",
        slug: "kokai",
        body: "…",
    })
    .await?;
    app.delete(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&writer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn page_13_publishers_approve_or_reject_changes(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let publisher = publisher().await?;
    let page = create!(Page::factory().published() { title: "Live", slug: "live" }).await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&writer)
        .json(edits("Approved title", "approved"))
        .await;
    let change = change_for(&page).await?.unwrap();

    app.post(format!("/admin/page-changes/{}/approval", change.id))
        .acting_as(&writer)
        .await
        .assert_forbidden();

    app.get("/admin")
        .acting_as(&publisher)
        .await
        .assert_inertia()
        .equals("cards.pages.0.pageTitle", "Live");

    app.post(format!("/admin/page-changes/{}/approval", change.id))
        .acting_as(&publisher)
        .await
        .assert_redirect();

    let page = Page::find(page.id).await?.unwrap();
    assert_eq!(
        (page.title.as_str(), page.slug.as_str()),
        ("Approved title", "approved")
    );
    assert!(change_for(&page).await?.is_none());
    assert!(
        PageRevision::first_where(PageRevision::page_id.eq(page.id) & PageRevision::title.eq("Live"))
            .await?
            .is_some(),
        "the replaced version is kept as a revision"
    );

    // A rejected change is simply dropped...
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&writer)
        .json(edits("Rejected", "approved"))
        .await;
    let change = change_for(&page).await?.unwrap();
    app.delete(format!("/admin/page-changes/{}", change.id))
        .acting_as(&publisher)
        .await
        .assert_redirect();
    assert!(change_for(&page).await?.is_none());
    assert_eq!(Page::find(page.id).await?.unwrap().title, "Approved title");

    Ok(())
}

#[laravel::test]
async fn page_13_only_the_author_can_withdraw_their_changes(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let other = User::factory().role("writer").with_two_factor().create().await?;
    let page = Page::factory().published().create().await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&writer)
        .json(edits("Mine", &page.slug))
        .await;
    let change = change_for(&page).await?.unwrap();

    app.delete(format!("/admin/page-changes/{}", change.id))
        .acting_as(&other)
        .await
        .assert_forbidden();

    app.delete(format!("/admin/page-changes/{}", change.id))
        .acting_as(&writer)
        .await
        .assert_redirect();
    assert!(change_for(&page).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn page_13_approval_rechecks_the_slug(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let publisher = publisher().await?;
    let page = Page::factory().published().create().await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&writer)
        .json(edits("Renamed", "about"))
        .await;
    let change = change_for(&page).await?.unwrap();

    // Someone else takes the slug while the change waits.
    create!(Page::factory() { slug: "about" }).await?;

    app.post(format!("/admin/page-changes/{}/approval", change.id))
        .acting_as(&publisher)
        .await
        .assert_invalid(&["slug"]);

    assert!(
        change_for(&page).await?.is_some(),
        "the change stays for the writer to fix"
    );
    assert_ne!(Page::find(page.id).await?.unwrap().slug, "about");

    Ok(())
}

#[laravel::test]
async fn page_13_an_approval_only_publishes_what_the_publisher_reviewed(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let publisher = publisher().await?;
    let page = create!(Page::factory().published() { title: "Live", slug: "live" }).await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&writer)
        .json(edits("Harmless", "live"))
        .await;
    let reviewed = change_for(&page).await?.unwrap();

    // The writer swaps the content while the publisher is looking at the first version.
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&writer)
        .json(edits("Swapped", "live"))
        .await;

    app.post(format!("/admin/page-changes/{}/approval", reviewed.id))
        .acting_as(&publisher)
        .await
        .assert_not_found();

    assert_eq!(Page::find(page.id).await?.unwrap().title, "Live");
    assert_eq!(change_for(&page).await?.unwrap().title, "Swapped");

    Ok(())
}

#[laravel::test]
async fn page_12_the_pages_list_finds_pages_awaiting_approval(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let waiting = create!(Page::factory().published() { title: "Live title", slug: "live" }).await?;
    create!(Page::factory().published() { title: "Untouched", slug: "untouched" }).await?;

    app.put(format!("/admin/pages/{}", waiting.id))
        .acting_as(&writer)
        .json(edits("Proposed title", "live"))
        .await
        .assert_redirect();

    app.get("/admin/pages?show=awaiting")
        .acting_as(&publisher().await?)
        .await
        .assert_inertia()
        .has_count("pages.data", 1)
        .equals("pages.data.0.id", waiting.id);

    Ok(())
}
