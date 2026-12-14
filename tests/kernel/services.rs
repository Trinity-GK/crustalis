use app::models::User;
use laravel::testing::prelude::*;

fn site_service() -> Application {
    app::testing::configure().with_env("APP_ROLE", "site").create()
}

#[cfg(module = "admin")]
fn admin_service() -> Application {
    app::testing::configure().with_env("APP_ROLE", "admin").create()
}

fn site_service_in_production_mode() -> Application {
    app::testing::configure()
        .with_envs([("APP_ROLE", "site"), ("APP_DEBUG", "false")])
        .create()
}

#[cfg(module = "admin")]
fn admin_service_in_production_mode() -> Application {
    app::testing::configure()
        .with_envs([("APP_ROLE", "admin"), ("APP_DEBUG", "false")])
        .create()
}

#[laravel::test(app = site_service)]
async fn svc_1_the_site_service_has_no_admin_routes(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/login").await.assert_ok();
    #[cfg(module = "accounts")]
    app.get("/register").await.assert_ok();

    for url in ["/admin", "/admin/pages", "/admin/system"] {
        app.get(url).acting_as(&admin).await.assert_not_found();
    }

    app.post("/admin/pages")
        .acting_as(&admin)
        .form([("title", "X"), ("slug", "x"), ("body", "X"), ("status", "published")])
        .await
        .assert_not_found();

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test(app = admin_service)]
async fn svc_1_the_admin_service_has_no_public_site(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/").await.assert_redirect_to("/admin");
    app.get("/register").await.assert_not_found();
    #[cfg(module = "pages")]
    {
        let page = cms_module_pages::models::Page::factory().published().create().await?;
        app.get(format!("/pages/{}", page.slug)).await.assert_not_found();
    }
    app.get("/login").await.assert_ok();
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin");

    Ok(())
}

#[laravel::test(app = site_service)]
async fn svc_2_the_site_renders_the_site_bundle(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_dont_see_html(r#"<meta name="robots" content="noindex, nofollow">"#);
}

#[cfg(module = "admin")]
#[laravel::test(app = admin_service)]
async fn svc_2_the_admin_renders_the_admin_bundle(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_see_html(r#"<meta name="robots" content="noindex, nofollow">"#);
}

#[laravel::test(app = site_service_in_production_mode)]
async fn svc_3_the_site_allows_no_inline_styles(app: Application) {
    app.get("/login")
        .await
        .assert_header_contains("content-security-policy", "style-src 'self' 'nonce-")
        .assert_header_contains("content-security-policy", "script-src 'nonce-");
}

#[cfg(module = "admin")]
#[laravel::test(app = admin_service_in_production_mode)]
async fn svc_3_only_the_admin_allows_inline_styles_for_nuxt_ui(app: Application) {
    app.get("/login")
        .await
        .assert_header_contains("content-security-policy", "style-src 'self' 'unsafe-inline'")
        .assert_header_contains("content-security-policy", "script-src 'nonce-");
}

/// SVC-6: a service that serves only the admin refuses to start without one (the admin module or a
/// custom admin); a service that serves both just has no admin.
#[laravel::test]
async fn svc_6_the_admin_service_needs_an_admin(_app: Application) {
    use app::config::cms::AppRole;

    assert_eq!(app::admin::missing(AppRole::Admin).is_some(), !cfg!(module = "admin"));
    assert_eq!(app::admin::missing(AppRole::All), None);
    assert_eq!(app::admin::missing(AppRole::Site), None);
}

/// SVC-6: without the admin module, `/admin` is nobody's page, staff aren't sent there, and pages use
/// the site's bundle.
#[cfg(not(module = "admin"))]
#[laravel::test]
async fn svc_6_without_the_admin_module_there_is_no_admin(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin").acting_as(&admin).await.assert_not_found();
    app.get("/admin/settings").acting_as(&admin).await.assert_not_found();
    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("links.admin", "");
    app.get("/login")
        .await
        .assert_ok()
        .assert_dont_see_html(r#"<meta name="robots" content="noindex, nofollow">"#);

    Ok(())
}
