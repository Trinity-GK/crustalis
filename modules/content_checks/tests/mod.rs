//! The content_checks module: its rules in the editor's Checks panel, in the editor's language, and
//! before publishing when the site's settings block publishing with errors.

use app::models::User;
use cms_module_pages::models::{Page, PageStatus};
use app::testing::sudo;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

fn rules_of(response: &serde_json::Value) -> Vec<String> {
    response["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| problem["rule"].as_str().unwrap().to_owned())
        .collect()
}

#[laravel::test]
async fn content_checks_1_the_panel_lists_its_rules_before_the_link_checks(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    let response = app
        .post("/admin/content-checks")
        .acting_as(&editor)
        .json(json!({
            "title": "About",
            "body": "![](/cat.png)\n\n[click here](/pages/nowhere)",
        }))
        .await
        .assert_ok()
        .json();

    // Without a module that draws share cards (og_images), a page needs an image of its own.
    let rules: Vec<String> = rules_of(&response)
        .into_iter()
        .filter(|rule| rule != "share-image")
        .collect();
    assert_eq!(rules, ["image-alt", "link-vague", "seo-description", "link-missing"]);
    assert_eq!(response["problems"][0]["severity"], "error");
    assert_eq!(response["problems"][0]["message"], "An image has no alt text: /cat.png");

    let japanese = app
        .post("/admin/content-checks")
        .acting_as(&editor)
        .header("accept-language", "ja")
        .json(json!({ "title": "About", "body": "![](/cat.png)", "excerpt": "Hi" }))
        .await
        .assert_ok()
        .json();
    assert_eq!(
        japanese["problems"][0]["message"],
        "画像に代替テキストがありません：/cat.png"
    );

    Ok(())
}

#[laravel::test]
async fn content_checks_2_the_editor_opens_with_the_saved_page_checked(app: Application) -> laravel::Result<()> {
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
        .equals("checks.0.severity", "warning");

    Ok(())
}

#[laravel::test]
async fn content_checks_3_its_errors_block_publishing_when_the_site_says_so(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    app.put("/admin/settings")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "site_name": "CMS", "block_publishing_with_errors": true }))
        .await
        .assert_redirect();
    let editor = editor().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(json!({ "title": "About", "slug": "about", "excerpt": "Who we are.", "body": "![](/cat.png)", "status": "published" }))
        .await
        .assert_invalid(&["status"]);
    // Warnings never block.
    app.post("/admin/pages")
        .acting_as(&editor)
        .json(json!({ "title": "About", "slug": "about", "excerpt": "Who we are.", "body": "[click here](/)", "status": "published" }))
        .await
        .assert_redirect_contains("/admin/pages/");

    Ok(())
}

fn switched_off() -> Application {
    app::testing::configure()
        .with_env("CONTENT_CHECKS_ENABLED", "false")
        .create()
}

#[laravel::test(app = switched_off)]
async fn content_checks_4_switched_off_only_the_link_checks_run(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    let response = app
        .post("/admin/content-checks")
        .acting_as(&editor)
        .json(json!({ "title": "About", "body": "![](/cat.png)\n\n[click here](/pages/nowhere)" }))
        .await
        .assert_ok()
        .json();

    let ours = ["image-alt", "link-vague", "seo-description", "share-image"];
    assert!(rules_of(&response).iter().all(|rule| !ours.contains(&rule.as_str())));
    assert!(rules_of(&response).contains(&"link-missing".to_owned()));

    Ok(())
}
