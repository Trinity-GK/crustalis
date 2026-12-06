use app::models::{Page, User};
use laravel::testing::prelude::*;

const STRONG_PASSWORD: &str = "Correct-Horse-42";

#[laravel::test]
async fn regular_users_cannot_open_the_admin_panel(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin").acting_as(&user).await.assert_forbidden();
    app.get("/admin/pages").acting_as(&user).await.assert_forbidden();
    app.get("/admin/users").acting_as(&user).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn editors_manage_pages_but_not_users(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.get("/admin/pages").acting_as(&editor).await.assert_ok();
    app.get("/admin/users").acting_as(&editor).await.assert_forbidden();

    app.post("/admin/users")
        .acting_as(&editor)
        .form([
            ("name", "Sneaky"),
            ("email", "sneaky@example.com"),
            ("role", "admin"),
            ("password", STRONG_PASSWORD),
            ("password_confirmation", STRONG_PASSWORD),
        ])
        .await
        .assert_forbidden();

    app.assert_database_missing("users", json!({ "email": "sneaky@example.com" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn admins_can_create_users_with_a_role(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/users")
        .acting_as(&admin)
        .form([
            ("name", "Ed"),
            ("email", "ed@example.com"),
            ("role", "editor"),
            ("password", STRONG_PASSWORD),
            ("password_confirmation", STRONG_PASSWORD),
        ])
        .await
        .assert_redirect_to("/admin/users");

    app.assert_database_has("users", json!({ "email": "ed@example.com", "role": "editor" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn admins_cannot_demote_suspend_or_delete_themselves(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let url = format!("/admin/users/{}", admin.id);

    app.put(&url)
        .acting_as(&admin)
        .form([
            ("name", admin.name.as_str()),
            ("email", admin.email.as_str()),
            ("role", "user"),
        ])
        .await
        .assert_invalid(&["role"]);

    app.put(&url)
        .acting_as(&admin)
        .form([
            ("name", admin.name.as_str()),
            ("email", admin.email.as_str()),
            ("role", "admin"),
            ("suspended", "true"),
        ])
        .await
        .assert_invalid(&["suspended"]);

    app.delete(&url).acting_as(&admin).await.assert_forbidden();

    app.assert_database_has(
        "users",
        json!({ "id": admin.id, "role": "admin", "suspended_at": null }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn admins_can_suspend_another_user(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;

    app.put(format!("/admin/users/{}", user.id))
        .acting_as(&admin)
        .form([
            ("name", user.name.as_str()),
            ("email", user.email.as_str()),
            ("role", "user"),
            ("suspended", "true"),
        ])
        .await
        .assert_redirect();

    app.assert_database_missing("users", json!({ "id": user.id, "suspended_at": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn editors_can_create_and_publish_pages(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .form([
            ("title", "About us"),
            ("slug", "about-us"),
            ("body", "Hello"),
            ("status", "published"),
        ])
        .await
        .assert_redirect_to("/admin/pages");

    app.get("/pages/about-us").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn slugs_must_be_url_safe(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .form([
            ("title", "Bad"),
            ("slug", "../etc/passwd"),
            ("body", "Hello"),
            ("status", "draft"),
        ])
        .await
        .assert_invalid(&["slug"]);

    Ok(())
}

#[laravel::test]
async fn drafts_are_hidden_from_the_public(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    let user = User::factory().create().await?;
    let editor = User::factory().editor().create().await?;
    let url = format!("/pages/{}", page.slug);

    app.get(&url).await.assert_not_found();
    app.get(&url).acting_as(&user).await.assert_not_found();
    app.get(&url).acting_as(&editor).await.assert_ok();

    Ok(())
}
