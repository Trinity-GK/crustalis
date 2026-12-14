use app::models::User;
use laravel::testing::prelude::*;

fn app_without_staff_two_factor() -> Application {
    app::testing::configure()
        .with_env("REQUIRE_STAFF_2FA", "false")
        .create()
}

#[cfg(module = "admin")]
#[laravel::test]
async fn role_2_regular_users_cannot_open_the_admin_panel(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_two_factor().create().await?;

    for url in ["/admin", "/admin/system"] {
        app.get(url).acting_as(&user).await.assert_forbidden();
    }

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test(app = app_without_staff_two_factor)]
async fn two_fa_9_staff_2fa_can_be_made_optional(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.get("/admin").acting_as(&editor).await.assert_ok();

    Ok(())
}
