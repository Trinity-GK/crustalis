//! Content checks before publishing: the editor's Checks panel and the setting that blocks
//! publishing with errors (see `docs/content.md`).

use app::models::{Page, PageStatus, User};
use app::testing::{staff_with, sudo, with_module};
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
            "body": "![](/cat.png)\n\n[click here](/pages/plans) and [gone](/pages/nowhere)",
        }))
        .await
        .assert_ok()
        .json();

    let problems = response["problems"].clone();
    let rules: Vec<&str> = problems
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["rule"].as_str().unwrap())
        .collect();
    assert_eq!(
        rules,
        [
            "image-alt",
            "link-vague",
            "seo-description",
            "link-unpublished",
            "link-missing"
        ]
    );
    assert_eq!(problems[0]["severity"], "error");
    assert_eq!(problems[0]["message"], "An image has no alt text: /cat.png");
    assert_eq!(
        problems[3]["hint"],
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
        .json(json!({ "title": "About", "body": "![](/cat.png)", "excerpt": "Hi" }))
        .await
        .assert_ok()
        .json();

    assert_eq!(
        response["problems"][0]["message"],
        "画像に代替テキストがありません：/cat.png"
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
        body: "# Hello",
        status: PageStatus::Draft,
    })
    .await?;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("checks.0.rule", "heading-h1")
        .equals("checks.0.severity", "warning")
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
        .json(page("published", "![](/cat.png)"))
        .await
        .assert_redirect_to("/admin/pages");

    assert!(Page::first_where(Page::slug.eq("about")).await?.unwrap().is_published());

    Ok(())
}

#[laravel::test]
async fn checks_6_the_setting_blocks_publishing_with_errors(app: Application) -> laravel::Result<()> {
    block_publishing(&app).await?;
    let editor = editor().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(page("published", "![](/cat.png)"))
        .await
        .assert_invalid(&["status"]);
    app.assert_database_count("pages", 0).await;

    // Drafts save anyway, and warnings never block.
    app.post("/admin/pages")
        .acting_as(&editor)
        .json(page("draft", "![](/cat.png)"))
        .await
        .assert_redirect_to("/admin/pages");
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
            "body": "[](/blog/old)",
            "status": "published",
        }))
        .await
        .assert_invalid(&["status"]);

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn checks_8_modules_add_their_own_checks(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    let response = app
        .post("/admin/content-checks")
        .acting_as(&editor)
        .json(json!({ "title": "About", "excerpt": "Hi", "body": "Lorem ipsum dolor sit amet." }))
        .await
        .assert_ok()
        .json();

    assert_eq!(response["problems"][0]["rule"], "examples-placeholder");

    Ok(())
}

fn examples_on() -> Application {
    with_module("examples", true).create()
}

#[laravel::test]
async fn checks_9_imports_keep_items_with_errors_as_drafts_where_blocked(app: Application) -> laravel::Result<()> {
    let folder = std::path::PathBuf::from(format!("target/checks-import-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    std::fs::write(
        folder.join("linked.md"),
        "---\ntitle: Linked\nstatus: published\ndescription: A page.\n---\n\nSee [](/pages/nowhere).\n",
    )?;
    std::fs::write(
        folder.join("fine.md"),
        "---\ntitle: Fine\nstatus: published\ndescription: A page.\n---\n\nAll good.\n",
    )?;

    let mut settings = (*app::support::settings::current().await?).clone();
    settings.block_publishing_with_errors = true;
    app::support::settings::save(&settings).await?;

    app.command(&format!("import:markdown {}", folder.display()))
        .await
        .assert_output_contains("“Linked” was imported as a draft: the content checks found errors.")
        .assert_exit_code(0);
    std::fs::remove_dir_all(&folder)?;

    assert_eq!(
        Page::first_where(Page::slug.eq("linked")).await?.unwrap().status,
        PageStatus::Draft
    );
    assert_eq!(
        Page::first_where(Page::slug.eq("fine")).await?.unwrap().status,
        PageStatus::Published
    );

    Ok(())
}
