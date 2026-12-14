use app::models::User;
use app::testing::staff_with;
use cms_module_pages::models::Page;
use laravel::model::create;
use laravel::testing::prelude::*;

fn live(request: laravel::testing::TestRequest) -> laravel::testing::TestRequest {
    request
        .header("precognition", "true")
        .header("precognition-validate-only", "slug")
}

#[laravel::test]
async fn val_2_live_validation_reports_only_the_requested_fields(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .header("precognition", "true")
        .header("precognition-validate-only", "slug")
        .json(json!({ "title": "", "slug": "Not A Slug!", "body": "", "status": "draft" }))
        .await
        .assert_unprocessable()
        .assert_header("precognition", "true")
        .assert_json_path_where("errors.slug", |slug: serde_json::Value| slug.is_array())
        .assert_json_missing_path("errors.title")
        .assert_json_missing_path("errors.body");

    Ok(())
}

#[laravel::test]
async fn val_2_valid_fields_get_a_precognition_success(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .header("precognition", "true")
        .header("precognition-validate-only", "title,slug")
        .json(json!({ "title": "About", "slug": "about", "body": "", "status": "draft" }))
        .await
        .assert_no_content()
        .assert_header("precognition", "true")
        .assert_header("precognition-success", "true");

    Ok(())
}

#[laravel::test]
async fn val_2_a_live_check_never_saves(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .header("precognition", "true")
        .json(json!({ "title": "About", "slug": "about", "body": "Hello", "status": "published" }))
        .await
        .assert_no_content()
        .assert_header("precognition-success", "true");

    app.assert_database_count("pages", 0).await;

    Ok(())
}

#[laravel::test]
async fn val_3_live_checks_on_items_need_the_types_permission(app: Application) -> laravel::Result<()> {
    // Pages, but no posts: live checks on posts are refused as saving them is.
    let pages_only = staff_with(&["admin.access", "pages.view", "pages.create", "pages.edit"]).await?;
    let poster = staff_with(&["admin.access", "posts.view", "posts.create", "posts.edit"]).await?;
    let post = Page::factory().post().create().await?;
    let probe = json!({ "title": "X", "slug": "Not A Slug!", "body": "x", "status": "draft" });

    live(app.post("/admin/content/post"))
        .acting_as(&pages_only)
        .json(probe.clone())
        .await
        .assert_forbidden();
    live(app.put(format!("/admin/content/post/{}", post.id)))
        .acting_as(&pages_only)
        .json(probe.clone())
        .await
        .assert_forbidden();

    live(app.post("/admin/content/post"))
        .acting_as(&poster)
        .json(probe.clone())
        .await
        .assert_unprocessable();
    live(app.put(format!("/admin/content/post/{}", post.id)))
        .acting_as(&poster)
        .json(probe.clone())
        .await
        .assert_unprocessable();

    // A type that isn't there, or the page type, which has its own screens.
    live(app.post("/admin/content/nothing"))
        .acting_as(&poster)
        .json(probe.clone())
        .await
        .assert_not_found();
    live(app.post("/admin/content/page"))
        .acting_as(&poster)
        .json(probe)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn val_3_live_checks_on_translations_follow_the_approval_rule(app: Application) -> laravel::Result<()> {
    // They can edit posts but not publish them, and only pages have approvals: a live post's
    // translation is refused to them, live check included.
    let writer = staff_with(&["admin.access", "posts.view", "posts.edit"]).await?;
    let post = create!(Page::factory().post().published() { slug: "live" }).await?;
    let draft = create!(Page::factory().post() { slug: "draft" }).await?;
    let probe = json!({ "title": "X", "slug": "Not A Slug!", "body": "x" });

    live(app.put(format!("/admin/pages/{}/translations/ja", post.id)))
        .acting_as(&writer)
        .json(probe.clone())
        .await
        .assert_forbidden();

    live(app.put(format!("/admin/pages/{}/translations/ja", draft.id)))
        .acting_as(&writer)
        .json(probe)
        .await
        .assert_unprocessable();

    Ok(())
}
