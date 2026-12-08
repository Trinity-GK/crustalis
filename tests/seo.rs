//! What search engines and old links see: titles and descriptions rendered on the server, and
//! permanent redirects from addresses a page used to have.

use app::models::{Page, PageChange, Role, User};
use laravel::model::create;
use laravel::testing::prelude::*;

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

fn site_name() -> String {
    laravel::config().app.name.clone()
}

async fn rename(app: &Application, by: &User, page: &Page, slug: &str) {
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(by)
        .json(json!({ "title": page.title, "slug": slug, "excerpt": "", "body": page.body, "status": "published" }))
        .await
        .assert_redirect();
}

async fn translate(app: &Application, by: &User, page: &Page, slug: &str) {
    app.put(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(by)
        .form([
            ("title", "ようこそ"),
            ("slug", slug),
            ("excerpt", "はじめに"),
            ("body", "本文"),
        ])
        .await
        .assert_redirect();
}

// --- Titles and descriptions on the server --------------------------------------------------------

#[laravel::test]
async fn seo_1_pages_have_their_title_and_description_without_javascript(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = create!(Page::factory().published() {
        slug: "about",
        title: "About us",
        excerpt: "Who we are.",
    })
    .await?;
    translate(&app, &editor, &page, "yokoso").await;

    app.get("/").await.assert_head().title(&site_name()).has("description");

    app.get("/pages/about")
        .await
        .assert_head()
        .title(&format!("About us · {}", site_name()))
        .meta("description", "Who we are.")
        .missing("robots");

    app.get("/ja/pages/yokoso")
        .await
        .assert_head()
        .title(&format!("ようこそ · {}", site_name()))
        .meta("description", "はじめに");

    Ok(())
}

#[laravel::test]
async fn seo_1_drafts_previewed_by_staff_are_hidden_from_search(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let draft = create!(Page::factory() { slug: "plans" }).await?;

    app.get(format!("/pages/{}", draft.slug))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_head()
        .has("robots");

    Ok(())
}

// --- Old addresses -------------------------------------------------------------------------------

#[laravel::test]
async fn seo_2_a_renamed_page_redirects_from_its_old_address(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = create!(Page::factory().published() { slug: "old-name" }).await?;

    rename(&app, &editor, &page, "new-name").await;

    app.get("/pages/old-name")
        .await
        .assert_status(301)
        .assert_header("location", "/pages/new-name");
    app.get("/pages/new-name").await.assert_ok();
    app.get("/pages/never-existed").await.assert_not_found();

    // Renamed again: both earlier addresses lead to the current one, without a chain.
    let page = Page::find_or_fail(page.id).await?;
    rename(&app, &editor, &page, "newest-name").await;
    for old in ["old-name", "new-name"] {
        app.get(format!("/pages/{old}"))
            .await
            .assert_header("location", "/pages/newest-name");
    }

    // Moving back to an old slug serves the page there again, and redirects from the others.
    let page = Page::find_or_fail(page.id).await?;
    rename(&app, &editor, &page, "old-name").await;
    app.get("/pages/old-name").await.assert_ok();
    app.get("/pages/newest-name")
        .await
        .assert_header("location", "/pages/old-name");

    Ok(())
}

#[laravel::test]
async fn seo_2_translations_redirect_from_their_old_address(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = create!(Page::factory().published() { slug: "welcome" }).await?;

    translate(&app, &editor, &page, "yokoso").await;
    translate(&app, &editor, &page, "irasshai").await;

    app.get("/ja/pages/yokoso")
        .await
        .assert_status(301)
        .assert_header("location", "/ja/pages/irasshai");

    Ok(())
}

#[laravel::test]
async fn seo_2_approved_renames_redirect_too(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let publisher = editor().await?;
    let page = create!(Page::factory().published() { slug: "pricing" }).await?;

    rename(&app, &writer, &page, "plans").await;
    let change = PageChange::first_where(PageChange::page_id.eq(page.id)).await?.unwrap();
    app.post(format!("/admin/page-changes/{}/approval", change.id))
        .acting_as(&publisher)
        .await
        .assert_redirect();

    app.get("/pages/pricing")
        .await
        .assert_header("location", "/pages/plans");

    Ok(())
}

#[laravel::test]
async fn seo_2_redirects_never_reveal_unpublished_pages(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = create!(Page::factory().published() { slug: "launch" }).await?;

    rename(&app, &editor, &page, "launch-2027").await;
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(
            json!({ "title": page.title, "slug": "launch-2027", "excerpt": "", "body": page.body, "status": "draft" }),
        )
        .await
        .assert_redirect();

    app.get("/pages/launch").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn seo_2_a_draft_cant_take_over_a_live_pages_old_address(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let writer = writer().await?;
    let live = create!(Page::factory().published() { slug: "pricing" }).await?;
    rename(&app, &editor, &live, "plans").await;

    let draft = create!(Page::factory() { slug: "scratch" }).await?;
    app.put(format!("/admin/pages/{}", draft.id))
        .acting_as(&writer)
        .json(json!({ "title": draft.title, "slug": "pricing", "excerpt": "", "body": draft.body, "status": "draft" }))
        .await
        .assert_redirect();
    assert_eq!(Page::find_or_fail(draft.id).await?.slug, "pricing");

    // Visitors still follow the live page's redirect; staff previewing see the draft.
    app.get("/pages/pricing")
        .await
        .assert_header("location", "/pages/plans");
    app.get("/pages/pricing").acting_as(&editor).await.assert_ok();

    Ok(())
}

// --- Structured data -----------------------------------------------------------------------------

#[laravel::test]
async fn seo_3_search_engines_get_structured_data(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    create!(Page::factory().published() { slug: "about", title: "About us", excerpt: "Who we are." }).await?;
    let draft = create!(Page::factory() { slug: "plans" }).await?;

    app.get("/")
        .await
        .assert_head()
        .schema("WebSite")
        .schema("Organization");

    let response = app.get("/pages/about").await;
    response.assert_head().schema("Article").schema("BreadcrumbList");
    let html = response.text();
    assert!(html.contains(r#""headline":"About us""#), "{html}");
    assert!(html.contains(r#""description":"Who we are.""#));
    assert!(html.contains("/pages/about"));

    // Drafts previewed by staff describe nothing.
    let preview = app
        .get(format!("/pages/{}", draft.slug))
        .acting_as(&editor)
        .await
        .text();
    assert!(!preview.contains("application/ld+json"));

    Ok(())
}
