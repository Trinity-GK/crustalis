use app::models::User;
use app::testing::sudo;
use laravel::testing::prelude::*;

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
