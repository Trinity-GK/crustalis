use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

const STRONG_PASSWORD: &str = "Correct-Horse-42";

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
    app.get("/admin").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn users_can_log_in_and_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: STRONG_PASSWORD }).await?;

    let response = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", STRONG_PASSWORD)])
        .await;

    response.assert_redirect_to("/dashboard").assert_authenticated_as(&user);

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_rejected(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: STRONG_PASSWORD }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn suspended_users_cannot_log_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().suspended() { password: STRONG_PASSWORD }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", STRONG_PASSWORD)])
        .await
        .assert_invalid_messages(&[("email", "suspended")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn suspended_users_are_signed_out_of_existing_sessions(app: Application) -> laravel::Result<()> {
    let user = User::factory().suspended().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn login_is_throttled_after_repeated_failures(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: STRONG_PASSWORD }).await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", STRONG_PASSWORD)])
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn registration_creates_a_regular_user_and_ignores_a_submitted_role(app: Application) {
    app.post("/register")
        .form([
            ("name", "Mallory"),
            ("email", "Mallory@Example.com"),
            ("password", STRONG_PASSWORD),
            ("password_confirmation", STRONG_PASSWORD),
            ("role", "admin"),
        ])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated();

    app.assert_database_has("users", json!({ "email": "mallory@example.com", "role": "user" }))
        .await;
}

#[laravel::test]
async fn registration_requires_a_strong_password(app: Application) {
    app.post("/register")
        .form([
            ("name", "Weak"),
            ("email", "weak@example.com"),
            ("password", "password"),
            ("password_confirmation", "password"),
        ])
        .await
        .assert_invalid(&["password"])
        .assert_guest();
}

#[laravel::test]
async fn changing_profile_requires_the_current_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: STRONG_PASSWORD }).await?;

    app.put("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", "New Name"),
            ("email", user.email.as_str()),
            ("current_password", "nope"),
        ])
        .await
        .assert_invalid(&["current_password"]);

    app.put("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", "New Name"),
            ("email", user.email.as_str()),
            ("current_password", STRONG_PASSWORD),
        ])
        .await
        .assert_redirect();

    app.assert_database_has("users", json!({ "id": user.id, "name": "New Name" }))
        .await;

    Ok(())
}
