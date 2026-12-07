use app::models::User;
use app::support::two_factor;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn current_code(user: &User) -> String {
    let secret = user.two_factor_secret.as_ref().expect("user has a 2FA secret");
    let now = u64::try_from(laravel::now().timestamp().as_second()).unwrap();

    two_factor::code_at(secret, now).unwrap()
}

async fn user_with_two_factor() -> laravel::Result<User> {
    create!(User::factory().with_two_factor() { password: PASSWORD }).await
}

#[laravel::test]
async fn two_fa_1_enabling_requires_password_and_a_confirmed_code(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    app.post("/settings/two-factor")
        .acting_as(&user)
        .form([("current_password", "wrong")])
        .await
        .assert_invalid(&["current_password"]);

    app.post("/settings/two-factor")
        .acting_as(&user)
        .form([("current_password", PASSWORD)])
        .await
        .assert_redirect();

    let pending = user.fresh().await?.expect("user exists");
    assert!(pending.two_factor_secret.is_some());
    assert!(!pending.has_two_factor(), "2FA must stay off until a code is confirmed");

    app.post("/settings/two-factor/confirmation")
        .acting_as(&pending)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);

    app.post("/settings/two-factor/confirmation")
        .acting_as(&pending)
        .form([("code", current_code(&pending).as_str())])
        .await
        .assert_redirect();

    let enabled = user.fresh().await?.expect("user exists");
    assert!(enabled.has_two_factor());
    assert_eq!(
        enabled.two_factor_recovery_codes.as_ref().map(|codes| codes.len()),
        Some(8)
    ); // 2FA-5

    Ok(())
}

#[laravel::test]
async fn two_fa_2_a_password_alone_does_not_log_in(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor().await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    login.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", current_code(&user).as_str())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn two_fa_2_the_challenge_expires_after_five_minutes(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor().await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    app.travel(6.minutes());

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", current_code(&user).as_str())])
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn two_fa_2_the_challenge_page_needs_a_pending_login(app: Application) {
    app.get("/two-factor-challenge").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn two_fa_4_a_code_works_only_once(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor().await?;
    let code = current_code(&user);

    for attempt in 0..2 {
        let login = app
            .post("/login")
            .form([("email", user.email.as_str()), ("password", PASSWORD)])
            .await;

        let challenge = app
            .post("/two-factor-challenge")
            .with_cookies_from(&login)
            .form([("code", code.as_str())])
            .await;

        match attempt {
            0 => challenge.assert_authenticated_as(&user),
            _ => challenge.assert_invalid(&["code"]).assert_guest(),
        };
    }

    Ok(())
}

#[laravel::test]
async fn two_fa_5_recovery_codes_are_single_use(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor().await?;
    let recovery_code = user.two_factor_recovery_codes.as_ref().unwrap()[0].clone();

    for attempt in 0..2 {
        let login = app
            .post("/login")
            .form([("email", user.email.as_str()), ("password", PASSWORD)])
            .await;

        let challenge = app
            .post("/two-factor-challenge")
            .with_cookies_from(&login)
            .form([("recovery_code", recovery_code.as_str())])
            .await;

        match attempt {
            0 => challenge.assert_authenticated_as(&user),
            _ => challenge.assert_invalid(&["recovery_code"]).assert_guest(),
        };
    }

    let remaining = user.fresh().await?.unwrap().two_factor_recovery_codes.unwrap();
    assert_eq!(remaining.len(), 7);

    Ok(())
}

#[laravel::test]
async fn two_fa_6_challenge_attempts_are_throttled(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor().await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    for _ in 0..5 {
        app.post("/two-factor-challenge")
            .with_cookies_from(&login)
            .form([("code", "000000")])
            .await
            .assert_invalid(&["code"]);
    }

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", current_code(&user).as_str())])
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn two_fa_7_disabling_requires_the_current_password(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor().await?;

    app.delete("/settings/two-factor")
        .acting_as(&user)
        .form([("current_password", "wrong")])
        .await
        .assert_invalid(&["current_password"]);

    assert!(user.fresh().await?.unwrap().has_two_factor());

    app.delete("/settings/two-factor")
        .acting_as(&user)
        .form([("current_password", PASSWORD)])
        .await
        .assert_redirect();

    let user = user.fresh().await?.unwrap();
    assert!(!user.has_two_factor());
    assert!(user.two_factor_secret.is_none());

    Ok(())
}

#[laravel::test]
async fn two_fa_8_secrets_never_reach_the_page(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor().await?;
    let secret = user.two_factor_secret.as_ref().unwrap().to_string();
    let recovery_code = user.two_factor_recovery_codes.as_ref().unwrap()[0].clone();

    for page in ["/dashboard", "/settings/two-factor"] {
        app.get(page)
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_dont_see(&secret)
            .assert_dont_see(&recovery_code);
    }

    Ok(())
}

#[laravel::test]
async fn two_fa_9_staff_must_set_up_2fa_before_using_the_admin_panel(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let secured_editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_redirect_to("/settings/two-factor");

    app.get("/admin").acting_as(&secured_editor).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn two_fa_10_admins_can_reset_another_users_2fa_but_not_their_own(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let user = User::factory().with_two_factor().create().await?;

    app.delete(format!("/admin/users/{}/two-factor", admin.id))
        .acting_as(&admin)
        .with_session(json!({ "auth": { "password_confirmed_at": laravel::now().timestamp().as_second() } }))
        .await
        .assert_forbidden();

    app.delete(format!("/admin/users/{}/two-factor", user.id))
        .acting_as(&admin)
        .with_session(json!({ "auth": { "password_confirmed_at": laravel::now().timestamp().as_second() } }))
        .await
        .assert_redirect();

    assert!(!user.fresh().await?.unwrap().has_two_factor());
    assert!(admin.fresh().await?.unwrap().has_two_factor());

    Ok(())
}

#[laravel::test]
async fn two_fa_3_codes_allow_one_step_of_clock_drift(_app: Application) -> laravel::Result<()> {
    let secret = two_factor::generate_secret();
    let now = u64::try_from(laravel::now().timestamp().as_second()).unwrap();

    let previous = two_factor::code_at(&secret, now - 30)?;
    let next = two_factor::code_at(&secret, now + 30)?;
    let stale = two_factor::code_at(&secret, now - 90)?;

    assert!(two_factor::verify(&secret, &previous, None)?.is_some());
    assert!(two_factor::verify(&secret, &next, None)?.is_some());
    assert!(two_factor::verify(&secret, &stale, None)?.is_none());
    assert!(two_factor::verify(&secret, "12345", None)?.is_none());
    assert!(two_factor::verify(&secret, "abcdef", None)?.is_none());

    Ok(())
}
