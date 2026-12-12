use app::models::User;
use app::testing::sudo;
use laravel::testing::prelude::*;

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
async fn val_3_live_validation_still_authorizes(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/users")
        .acting_as(&editor)
        .header("precognition", "true")
        .header("precognition-validate-only", "email")
        .json(json!({ "name": "X", "email": "x@example.com", "role": "admin" }))
        .await
        .assert_forbidden();

    app.post("/admin/users")
        .acting_as(&admin)
        .with_session(sudo())
        .header("precognition", "true")
        .header("precognition-validate-only", "email")
        .json(json!({ "name": "X", "email": admin.email, "role": "user" }))
        .await
        .assert_unprocessable()
        .assert_json_path_where("errors.email", |email: serde_json::Value| email.is_array());

    Ok(())
}
