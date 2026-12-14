//! The person's own settings: profile, password, sessions and devices, and the limit the password
//! forms share.

use app::models::User;
use app::testing::sudo;
use cms_module_accounts::mail::EmailChangedEmail;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn database_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

#[laravel::test]
async fn auth_6_profile_changes_require_the_current_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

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
            ("current_password", PASSWORD),
        ])
        .await
        .assert_redirect();

    app.assert_database_has("users", json!({ "id": user.id, "name": "New Name" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn auth_7_changing_password_signs_out_other_sessions(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    let other_device = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    app.get("/dashboard").with_cookies_from(&other_device).await.assert_ok();

    let this_device = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    app.put("/settings/password")
        .with_cookies_from(&this_device)
        .form([
            ("current_password", PASSWORD),
            ("password", "Another-Horse-43"),
            ("password_confirmation", "Another-Horse-43"),
        ])
        .await
        .assert_redirect();

    app.get("/dashboard")
        .with_cookies_from(&other_device)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn auth_12_a_new_email_is_confirmed_again_and_the_old_one_is_told(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let user = create!(User::factory() { email: "old@example.com", password: PASSWORD }).await?;

    app.put("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", user.name.as_str()),
            ("email", "new@example.com"),
            ("current_password", PASSWORD),
        ])
        .await
        .assert_redirect();

    let user = user.fresh().await?.unwrap();
    assert!(user.email_verified_at.is_none());
    mail.assert_queued_where::<app::mail::VerifyEmailEmail>(|email| email.has_to("new@example.com"));
    mail.assert_queued_where::<EmailChangedEmail>(|email| {
        email.has_to("old@example.com") && email.mailable().new_email == "new@example.com"
    });
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");

    // Saving the profile without a new address changes nothing about verification.
    let verified = create!(User::factory() { password: PASSWORD }).await?;
    app.put("/settings/profile")
        .acting_as(&verified)
        .form([
            ("name", "Renamed"),
            ("email", verified.email.as_str()),
            ("current_password", PASSWORD),
        ])
        .await
        .assert_redirect();
    assert!(verified.fresh().await?.unwrap().email_verified_at.is_some());

    Ok(())
}

#[laravel::test(app = database_sessions)]
async fn sess_1_session_ids_never_reach_the_browser(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    let page = app.get("/settings/sessions").with_cookies_from(&login).await;
    page.assert_ok();

    let ids: Vec<String> = laravel::db::table("sessions").pluck::<String>("id").await?;
    for id in ids {
        page.assert_dont_see(&id);
    }

    Ok(())
}

#[laravel::test(app = database_sessions)]
async fn sess_2_another_device_can_be_signed_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    let phone = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;
    let laptop = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    let ids: Vec<String> = laravel::db::table("sessions").pluck::<String>("id").await?;
    assert_eq!(ids.len(), 2);

    let laptop_hash = std::cell::RefCell::new(String::new());
    app.get("/settings/sessions")
        .with_cookies_from(&phone)
        .await
        .assert_inertia()
        .satisfies("sessions", |sessions: Vec<serde_json::Value>| {
            let other = sessions.iter().find(|session| session["isCurrent"] == false);
            *laptop_hash.borrow_mut() = other
                .and_then(|session| session["id"].as_str())
                .unwrap_or_default()
                .to_owned();
            other.is_some()
        });
    let laptop_hash = laptop_hash.into_inner();

    app.delete(format!("/settings/sessions/{laptop_hash}"))
        .with_cookies_from(&phone)
        .with_session(sudo())
        .await
        .assert_redirect();

    app.get("/dashboard")
        .with_cookies_from(&laptop)
        .await
        .assert_redirect_to("/login");
    app.get("/dashboard").with_cookies_from(&phone).await.assert_ok();

    Ok(())
}

/// Someone holding a session can't guess the password by spreading tries over the forms that ask
/// for it: they share one hourly limit on top of their own.
#[laravel::test]
async fn sudo_4_password_forms_share_one_limit(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let forms: [(&str, &str, &str); 5] = [
        ("POST", "/confirm-password", "password"),
        ("PUT", "/settings/profile", "current_password"),
        ("PUT", "/settings/password", "current_password"),
        ("DELETE", "/settings/account", "password"),
        ("DELETE", "/settings/sessions", "current_password"),
    ];

    for (method, path, field) in forms {
        for _ in 0..6 {
            let request = match method {
                "POST" => app.post(path),
                "PUT" => app.put(path),
                _ => app.delete(path),
            };
            request
                .acting_as(&user)
                .json(serde_json::json!({ field: "wrong", "name": "Me", "email": user.email }))
                .await
                .assert_invalid(&[field]);
        }
    }
    app.post("/settings/two-factor")
        .acting_as(&user)
        .form([("current_password", "wrong")])
        .await
        .assert_status(429);

    Ok(())
}
