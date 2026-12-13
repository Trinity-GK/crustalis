//! Showcase mode (`SHOWCASE_MODE=true`): fake data, and nothing a visitor does is saved.

use app::models::{Page, PageTranslation, User};
use app::seeders::DEMO_PASSWORD;
use app::support::showcase::REFUSED;
use laravel::model::create;
use laravel::testing::prelude::*;

fn showcase() -> Application {
    app::testing::configure()
        .with_env("SHOWCASE_MODE", "true")
        .with_env("REQUIRE_STAFF_2FA", "false")
        .create()
}

async fn admin() -> laravel::Result<User> {
    create!(User::factory().admin() { password: DEMO_PASSWORD }).await
}

#[laravel::test]
async fn showcase_1_the_seeder_only_runs_in_a_showcase(_app: Application) -> laravel::Result<()> {
    let refused = app::seeders::showcase().await.unwrap_err().to_string();

    assert!(refused.contains("only runs in showcase mode"), "{refused}");
    assert_eq!(User::query().count().await?, 0);
    Ok(())
}

#[laravel::test(app = showcase)]
async fn showcase_2_the_seeder_fills_every_area(_app: Application) -> laravel::Result<()> {
    app::seeders::showcase().await?;

    assert!(User::query().count().await? > 20);
    assert!(User::first_where(User::suspended_at.is_not_null()).await?.is_some());
    let posts = Page::query().filter(Page::content_type.eq("post")).count().await?;
    assert!(posts >= 8, "{posts} posts");
    assert!(PageTranslation::query().count().await? >= 8);
    // Modules fill their own tables, when a preset installs them.
    for (module, table) in [("comments", "comments"), ("contact", "contact_messages")] {
        if app::modules::is_installed(module) {
            assert!(laravel::db::table(table).count().await? > 0, "{table}");
        }
    }
    Ok(())
}

#[laravel::test(app = showcase)]
async fn showcase_3_people_sign_in_and_browse_but_nothing_is_saved(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let writer = create!(User::factory() { name: "Wren", role: "writer" }).await?;

    app.post("/login")
        .form([("email", admin.email.as_str()), ("password", DEMO_PASSWORD)])
        .await
        .assert_redirect();
    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("showcase.password", DEMO_PASSWORD)
        .equals("showcase.accounts.0.email", "demo-admin@example.test");

    // An Inertia form goes back (303, so the browser follows with a GET) with the notice.
    app.put(format!("/admin/users/{}", writer.id))
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("referer", format!("/admin/users/{}/edit", writer.id))
        .json(json!({ "name": "Changed", "email": writer.email, "role": "admin" }))
        .await
        .assert_status(303)
        .assert_redirect_to(format!("/admin/users/{}/edit", writer.id))
        .assert_session_has("status", REFUSED);
    // Anything else gets a 403.
    app.delete(format!("/admin/users/{}", writer.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_json_path("message", REFUSED);
    let unchanged = User::find(writer.id).await?.unwrap();
    assert_eq!((unchanged.name.as_str(), unchanged.role.as_str()), ("Wren", "writer"));

    // Live validation and the editor's lock still answer.
    app.put(format!("/admin/users/{}", writer.id))
        .acting_as(&admin)
        .header("precognition", "true")
        .header("precognition-validate-only", "name")
        .json(json!({ "name": "Wren" }))
        .await
        .assert_status(204);
    if app::modules::is_installed("pages") {
        let page = create!(Page::factory() { slug: "locked" }).await?;
        app.post(format!("/admin/pages/{}/lock", page.id))
            .acting_as(&admin)
            .header("accept", "application/json")
            .await
            .assert_successful();
    }

    Ok(())
}

#[laravel::test]
async fn showcase_4_a_real_site_never_shares_the_demo_logins(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_inertia()
        .equals("showcase", serde_json::Value::Null);

    // A real site's admin still saves.
    let admin = User::factory().admin().with_two_factor().create().await?;
    app.put("/admin/settings")
        .acting_as(&admin)
        .with_session(app::testing::sudo())
        .json(json!({ "site_name": "Kept" }))
        .await
        .assert_redirect();
    assert_eq!(app::support::settings::current().await?.site_name, "Kept");
    Ok(())
}
