//! A site that replaces the built-in admin with its own (`cms_kernel::admin::replace`). The
//! replacement holds for the whole process, so these tests have a binary of their own.

use app::models::User;
use app::testing::staff_with;
use laravel::model::create;
use laravel::prelude::*;
use laravel::testing::prelude::*;

/// The custom admin: a dashboard and a list of people of its own, built on the kernel's models.
fn custom_admin(route: &mut Router) {
    route.get("/", dashboard);
    route.get("/people", people);
}

async fn dashboard(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    Ok(format!("Custom admin for {}", user.name).into_response())
}

async fn people() -> laravel::Result<Response> {
    let names: Vec<String> = User::query().get().await?.into_iter().map(|user| user.name).collect();
    Ok(names.join("\n").into_response())
}

fn create() -> Application {
    app::admin::replace(custom_admin);
    app::testing::create()
}

/// The custom admin answers `/admin`, behind the same guards as the built-in one.
#[laravel::test(app = create)]
async fn the_custom_admin_is_served_to_staff_only(app: Application) -> laravel::Result<()> {
    assert!(app::admin::is_replaced());
    let staff = staff_with(&["admin.access"]).await?;
    app.get("/admin")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_see("Custom admin for");

    create!(User::factory() { name: "Grace Hopper" }).await?;
    app.get("/admin/people")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_see("Grace Hopper");

    app.get("/admin").await.assert_redirect_to("/login");
    let customer = User::factory().create().await?;
    app.get("/admin").acting_as(&customer).await.assert_forbidden();

    Ok(())
}

/// The kernel's and the modules' admin screens are left out; the rest of every module stays.
#[laravel::test(app = create)]
async fn built_in_screens_go_and_modules_stay(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    for screen in [
        "/admin/pages/create",
        "/admin/content-model",
        "/admin/settings",
        "/admin/redirects",
        "/admin/menus",
    ] {
        app.get(screen).acting_as(&admin).await.assert_not_found();
    }

    // The public site, modules' site pages and their permissions are all still there.
    #[cfg(module = "pages")]
    {
        create!(cms_module_pages::models::Page::factory().published() { title: "Hello", slug: "hello" }).await?;
        app.get("/pages/hello").await.assert_ok();
    }
    // (Presets leave some modules out.)
    if app::modules::is_installed("contact") {
        app.get("/contact").await.assert_ok();
    }
    if app::modules::is_installed("redirects") {
        let keys: Vec<&str> = app::models::Permission::all()
            .iter()
            .map(|permission| permission.key())
            .collect();
        assert!(keys.contains(&"redirects.manage"));
    }

    // Modules' features are reachable from Rust, as the AI tools reach them.
    #[cfg(module = "pages")]
    {
        let listed = app::tools::call(&admin, &laravel::config(), true, "content_list", json!({}))
            .await
            .unwrap();
        assert_eq!(listed["items"][0]["title"], "Hello");
    }

    Ok(())
}

/// The AI assistants' overview is the core's, plus what installed modules add: content types come
/// from the pages module.
#[laravel::test]
async fn the_site_overview_takes_sections_from_modules(_app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let overview = app::tools::call(&admin, &laravel::config(), true, "site_overview", json!({}))
        .await
        .map_err(laravel::Error::msg)?;

    for key in ["site", "languages", "modules", "you"] {
        assert!(overview.get(key).is_some(), "{key}");
    }
    assert_eq!(
        overview.get("content_types").is_some(),
        app::modules::is_installed("pages")
    );

    Ok(())
}
