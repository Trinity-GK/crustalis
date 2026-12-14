//! Admin → Users: creating, editing, suspending and deleting accounts, and resetting two-factor.

use app::models::User;
use app::testing::sudo;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";


#[laravel::test]
async fn role_4_admins_can_create_users_with_a_role(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.post("/admin/users")
        .acting_as(&admin)
        .with_session(sudo())
        .form([
            ("name", "Ed"),
            ("email", "Ed@Example.com"),
            ("role", "editor"),
            ("password", PASSWORD),
            ("password_confirmation", PASSWORD),
        ])
        .await
        .assert_redirect_contains("/admin/users/");

    app.assert_database_has("users", json!({ "email": "ed@example.com", "role": "editor" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn role_4_admins_can_suspend_another_user(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let user = User::factory().create().await?;

    app.put(format!("/admin/users/{}", user.id))
        .acting_as(&admin)
        .with_session(sudo())
        .form([
            ("name", user.name.as_str()),
            ("email", user.email.as_str()),
            ("role", "user"),
            ("suspended", "true"),
        ])
        .await
        .assert_redirect();

    assert!(user.fresh().await?.unwrap().is_suspended());

    Ok(())
}

#[laravel::test]
async fn admin_1_admins_cannot_demote_suspend_or_delete_themselves(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let url = format!("/admin/users/{}", admin.id);

    app.put(&url)
        .acting_as(&admin)
        .with_session(sudo())
        .form([
            ("name", admin.name.as_str()),
            ("email", admin.email.as_str()),
            ("role", "user"),
        ])
        .await
        .assert_invalid(&["role"]);

    app.put(&url)
        .acting_as(&admin)
        .with_session(sudo())
        .form([
            ("name", admin.name.as_str()),
            ("email", admin.email.as_str()),
            ("role", "admin"),
            ("suspended", "true"),
        ])
        .await
        .assert_invalid(&["suspended"]);

    app.delete(&url)
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_forbidden();

    let admin = admin.fresh().await?.unwrap();
    assert!(admin.is_admin() && !admin.is_suspended());

    Ok(())
}

#[laravel::test]
async fn admin_2_setting_a_users_password_signs_them_out(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let user = laravel::model::create!(User::factory() { password: PASSWORD }).await?;

    let users_session = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    app.put(format!("/admin/users/{}", user.id))
        .acting_as(&admin)
        .with_session(sudo())
        .form([
            ("name", user.name.as_str()),
            ("email", user.email.as_str()),
            ("role", "user"),
            ("password", "Brand-New-Pass-77"),
            ("password_confirmation", "Brand-New-Pass-77"),
        ])
        .await
        .assert_redirect();

    app.get("/dashboard")
        .with_cookies_from(&users_session)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn two_fa_10_admins_can_reset_another_users_2fa_but_not_their_own(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let user = User::factory().with_two_factor().create().await?;

    app.delete(format!("/admin/users/{}/two-factor", admin.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_forbidden();

    app.delete(format!("/admin/users/{}/two-factor", user.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();

    assert!(!user.fresh().await?.unwrap().has_two_factor());
    assert!(admin.fresh().await?.unwrap().has_two_factor());

    Ok(())
}

#[laravel::test]
async fn sudo_5_the_account_forms_ask_for_the_password_when_they_open(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let user = User::factory().create().await?;

    for url in [
        "/admin/users/create".to_owned(),
        format!("/admin/users/{}/edit", user.id),
        "/admin/roles/create".to_owned(),
        "/settings/account".to_owned(),
    ] {
        app.get(&url)
            .acting_as(&admin)
            .await
            .assert_redirect_to("/confirm-password");
        app.get(&url).acting_as(&admin).with_session(sudo()).await.assert_ok();
    }

    Ok(())
}

#[laravel::test]
async fn val_3_live_validation_on_the_user_form_still_authorizes(app: Application) -> laravel::Result<()> {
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
