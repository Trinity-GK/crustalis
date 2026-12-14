//! Admin → Sites.

use app::models::{User};
use app::testing::sudo;
use laravel::testing::prelude::*;

#[laravel::test]
async fn val_3_live_validation_still_authorizes(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    // Sites check who may save in the form itself, so a live check is refused too.
    app.post("/admin/sites")
        .acting_as(&editor)
        .with_session(sudo())
        .header("precognition", "true")
        .header("precognition-validate-only", "key")
        .json(json!({ "name": "Shop", "key": "Not a key" }))
        .await
        .assert_forbidden();

    app.post("/admin/sites")
        .acting_as(&admin)
        .with_session(sudo())
        .header("precognition", "true")
        .header("precognition-validate-only", "key")
        .json(json!({ "name": "Shop", "key": "Not a key" }))
        .await
        .assert_unprocessable()
        .assert_json_path_where("errors.key", |key: serde_json::Value| key.is_array());

    Ok(())
}
