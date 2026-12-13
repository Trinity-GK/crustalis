//! Content checks before publishing: the editor's Checks panel and the setting that blocks
//! publishing with errors (see `docs/content.md`).

use app::models::User;
use cms_module_pages::models::{Page, PageStatus};
use app::testing::{staff_with, sudo};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

fn page(status: &str, body: &str) -> serde_json::Value {
    json!({
        "title": "About",
        "slug": "about",
        "excerpt": "Who we are.",
        "body": body,
        "status": status,
    })
}

async fn block_publishing(app: &Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    app.put("/admin/settings")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "site_name": "CMS", "block_publishing_with_errors": true }))
        .await
        .assert_redirect();
    assert!(app::support::settings::current().await?.block_publishing_with_errors);
    Ok(())
}

/// The kernel checks links to the site's own pages; the content_checks module and plugins add the
/// rest (their tests are in their modules).
#[laravel::test]
async fn checks_1_the_panel_lists_problems_as_the_editor_types(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    create!(Page {
        title: "Draft plans",
        slug: "plans",
        path: "plans",
        body: "Soon.",
        status: PageStatus::Draft,
    })
    .await?;

    let response = app
        .post("/admin/content-checks")
        .acting_as(&editor)
        .json(json!({
            "title": "About",
            "body": "[our plans](/pages/plans) and [gone](/pages/nowhere)",
        }))
        .await
        .assert_ok()
        .json();

    let problems: Vec<serde_json::Value> = response["problems"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|problem| problem["rule"].as_str().unwrap().starts_with("link-"))
        .cloned()
        .collect();
    let rules: Vec<&str> = problems.iter().map(|p| p["rule"].as_str().unwrap()).collect();
    assert_eq!(rules, ["link-unpublished", "link-missing"]);
    assert_eq!(problems[1]["severity"], "error");
    assert_eq!(
        problems[1]["message"],
        "A link goes to a page that doesn't exist: /pages/nowhere"
    );
    assert_eq!(
        problems[0]["hint"],
        "Publish “Draft plans” first, or visitors get a “not found” page."
    );

    Ok(())
}

#[laravel::test]
async fn checks_2_messages_follow_the_editor_language(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    let response = app
        .post("/admin/content-checks")
        .acting_as(&editor)
        .header("accept-language", "ja")
        .json(json!({ "title": "About", "body": "[gone](/pages/nowhere)", "excerpt": "Hi" }))
        .await
        .assert_ok()
        .json();

    let missing = response["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|problem| problem["rule"] == "link-missing")
        .unwrap()
        .clone();
    assert_eq!(
        missing["message"],
        "存在しないページへのリンクがあります：/pages/nowhere"
    );

    Ok(())
}

#[laravel::test]
async fn checks_3_only_staff_who_write_content_may_check(app: Application) -> laravel::Result<()> {
    let viewer = staff_with(&["admin.access"]).await?;

    app.post("/admin/content-checks")
        .acting_as(&viewer)
        .json(json!({ "title": "x", "body": "y" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn checks_4_the_editor_opens_with_the_saved_page_checked(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = create!(Page {
        title: "About",
        slug: "about",
        path: "about",
        excerpt: Some("Who we are.".to_owned()),
        body: "See [the plans](/pages/plans).",
        status: PageStatus::Draft,
    })
    .await?;
    create!(Page {
        title: "Plans",
        slug: "plans",
        path: "plans",
        body: "Soon.",
        status: PageStatus::Draft
    })
    .await?;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies("checks", |checks: Vec<serde_json::Value>| {
            checks
                .iter()
                .any(|check| check["rule"] == "link-unpublished" && check["severity"] == "warning")
        })
        .equals("blockPublishingWithErrors", false);

    app.get("/admin/content/post/create")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("checks", json!([]))
        .equals("blockPublishingWithErrors", false);

    Ok(())
}

#[laravel::test]
async fn checks_5_errors_dont_block_publishing_by_default(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(page("published", "[gone](/pages/nowhere)"))
        .await
        .assert_redirect_contains("/admin/pages/");

    assert!(Page::first_where(Page::slug.eq("about")).await?.unwrap().is_published());

    Ok(())
}

#[laravel::test]
async fn checks_6_the_setting_blocks_publishing_with_errors(app: Application) -> laravel::Result<()> {
    block_publishing(&app).await?;
    let editor = editor().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(page("published", "[gone](/pages/nowhere)"))
        .await
        .assert_invalid(&["status"]);
    app.assert_database_count("pages", 0).await;

    // Drafts save anyway, and warnings never block.
    app.post("/admin/pages")
        .acting_as(&editor)
        .json(page("draft", "[gone](/pages/nowhere)"))
        .await
        .assert_redirect_contains("/admin/pages/");
    let saved = Page::first_where(Page::slug.eq("about")).await?.unwrap();

    app.put(format!("/admin/pages/{}", saved.id))
        .acting_as(&editor)
        .json(page("published", "[click here](/)"))
        .await
        .assert_redirect();
    assert!(Page::find(saved.id).await?.unwrap().is_published());

    app.get(format!("/admin/pages/{}/edit", saved.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("blockPublishingWithErrors", true);

    Ok(())
}

#[laravel::test]
async fn checks_7_entries_are_blocked_the_same_way(app: Application) -> laravel::Result<()> {
    block_publishing(&app).await?;
    let editor = editor().await?;

    app.post("/admin/content/post")
        .acting_as(&editor)
        .json(json!({
            "title": "News",
            "slug": "news",
            "excerpt": "What's new.",
            "body": "[the old post](/blog/old)",
            "status": "published",
        }))
        .await
        .assert_invalid(&["status"]);

    Ok(())
}
