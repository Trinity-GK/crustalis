use app::models::{AuditLog, Page, User};
use app::testing::sudo;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn app_without_staff_two_factor() -> Application {
    app::testing::configure()
        .with_env("REQUIRE_STAFF_2FA", "false")
        .create()
}

#[laravel::test]
async fn role_2_regular_users_cannot_open_the_admin_panel(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_two_factor().create().await?;

    for url in ["/admin", "/admin/pages", "/admin/pages/create", "/admin/users"] {
        app.get(url).acting_as(&user).await.assert_forbidden();
    }

    app.post("/admin/pages")
        .acting_as(&user)
        .form([("title", "X"), ("slug", "x"), ("body", "X"), ("status", "published")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn role_3_editors_manage_pages_but_not_users(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let other = User::factory().create().await?;

    app.get("/admin/pages").acting_as(&editor).await.assert_ok();
    app.get("/admin/users").acting_as(&editor).await.assert_forbidden();

    app.post("/admin/users")
        .acting_as(&editor)
        .form([
            ("name", "Sneaky"),
            ("email", "sneaky@example.com"),
            ("role", "admin"),
            ("password", PASSWORD),
            ("password_confirmation", PASSWORD),
        ])
        .await
        .assert_forbidden();

    app.delete(format!("/admin/users/{}", other.id))
        .acting_as(&editor)
        .await
        .assert_forbidden();

    app.assert_database_missing("users", json!({ "email": "sneaky@example.com" }))
        .await;

    Ok(())
}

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

#[laravel::test(app = app_without_staff_two_factor)]
async fn two_fa_9_staff_2fa_can_be_made_optional(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.get("/admin").acting_as(&editor).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn admin_3_overview_activity_links_to_what_it_is_about(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let post = create!(Page::factory().post() { title: "News", slug: "news" }).await?;
    let gone = create!(Page::factory() { slug: "gone", deleted_at: Some(laravel::now()) }).await?;
    let about = |event: &'static str, id: u64| {
        create!(AuditLog {
            event: event,
            description: event,
            subject_type: Some("page"),
            subject_id: Some(id as i64),
            created_at: laravel::now(),
        })
    };
    let about_post = about("entry.created", post.id).await?;
    let about_gone = about("page.trashed", gone.id).await?;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals(
            &format!("activityLinks.{}", about_post.id),
            format!("/admin/content/post/{}/edit", post.id),
        )
        .missing(&format!("activityLinks.{}", about_gone.id));

    Ok(())
}
