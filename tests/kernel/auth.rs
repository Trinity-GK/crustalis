use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn app_without_email_verification() -> Application {
    app::testing::configure()
        .with_env("REQUIRE_EMAIL_VERIFICATION", "false")
        .create()
}

#[laravel::test]
async fn auth_1_guests_are_redirected_to_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
    #[cfg(module = "admin")]
    app.get("/admin").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn auth_1_users_can_log_in_and_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn auth_2_wrong_credentials_get_one_generic_message(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    for email in [user.email.as_str(), "nobody@example.com"] {
        app.post("/login")
            .form([("email", email), ("password", "wrong-password")])
            .await
            .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
            .assert_guest();
    }

    Ok(())
}

#[laravel::test]
async fn auth_3_login_is_throttled_after_repeated_failures(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn auth_3_guesses_from_many_addresses_add_up_per_account(app: Application) -> laravel::Result<()> {
    use app::http::handlers::sessions::ACCOUNT_LIMIT;

    let user = create!(User::factory() { password: PASSWORD }).await?;

    // Wrong passwords for this account from all over the internet, a few per address.
    for _ in 0..30 {
        laravel::rate_limit::hit(&format!("login:{}", user.email), ACCOUNT_LIMIT).await?;
    }

    app.post("/login")
        .form([("email", user.email.to_uppercase().as_str()), ("password", PASSWORD)])
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn auth_8_suspended_users_cannot_log_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().suspended() { password: PASSWORD }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await
        .assert_invalid_messages(&[("email", "suspended")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn auth_8_suspended_users_are_signed_out_of_existing_sessions(app: Application) -> laravel::Result<()> {
    let user = User::factory().suspended().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn auth_11_staff_confirm_their_email_before_the_admin_panel(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().unverified().create().await?;

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_redirect_to("/verify-email");
    app.get("/admin")
        .acting_as(&editor)
        .header("accept", "application/json")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = app_without_email_verification)]
async fn auth_11_verification_can_be_switched_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.get("/dashboard").acting_as(&user).await.assert_ok();

    Ok(())
}
