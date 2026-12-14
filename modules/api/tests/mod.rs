//! The api module: personal access tokens, the token-authenticated endpoints, and their OpenAPI
//! document and reference page.

// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use app::models::{Site, User};
use cms_module_pages::models::Page;
use app::modules::api::models::PersonalAccessToken;
use app::testing::sudo;
use laravel::model::create;
use laravel::testing::prelude::*;
use std::collections::BTreeSet;

const PASSWORD: &str = "Correct-Horse-42";
const SHOP: &str = "shop.test";

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

async fn shop() -> laravel::Result<Site> {
    create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await
}

async fn token_for(user: &User) -> laravel::Result<()> {
    create!(PersonalAccessToken {
        user_id: user.id,
        name: "CLI",
        token_hash: "0".repeat(64),
        prefix: "cms_0000",
        abilities: r#"["profile:read"]"#,
    })
    .await?;

    Ok(())
}

async fn tokens_of(user: &User) -> laravel::Result<u64> {
    PersonalAccessToken::query()
        .filter(PersonalAccessToken::user_id.eq(user.id))
        .count()
        .await
}

#[laravel::test]
async fn requests_with_bad_tokens_are_throttled_too(app: Application) {
    // The limit counts per minute: a slow machine mustn't cross into the next one halfway.
    app.freeze_time();
    for _ in 0..120 {
        app.get("/api/me")
            .header("authorization", "Bearer cms_not-a-real-token")
            .await
            .assert_unauthorized();
    }

    app.get("/api/me")
        .header("authorization", "Bearer cms_not-a-real-token")
        .await
        .assert_too_many_requests();
}

async fn token(app: &Application, user: &User) -> String {
    app.post("/settings/api-tokens")
        .acting_as(user)
        .with_session(sudo())
        .form([
            ("name", "Docs"),
            ("abilities[]", "profile:read"),
            ("abilities[]", "pages:read"),
        ])
        .await
        .session("api_token_created")
        .and_then(|token| token.as_str().map(str::to_owned))
        .expect("a token was created")
}

fn keys(value: &serde_json::Value) -> BTreeSet<String> {
    value.as_object().expect("an object").keys().cloned().collect()
}

fn documented(spec: &serde_json::Value, schema: &str) -> BTreeSet<String> {
    keys(&spec["components"]["schemas"][schema]["properties"])
}

#[laravel::test]
async fn api_docs_describe_every_field_the_api_returns(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Page::factory().published() { slug: "hello", excerpt: "Hi" }).await?;
    let token = token(&app, &user).await;

    let spec = app.get("/api/openapi.json").await.assert_ok().json();
    assert_eq!(spec["openapi"], "3.1.0");

    let me = app
        .get("/api/me")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .json();
    assert_eq!(
        keys(&me),
        documented(&spec, "ApiUser"),
        "ApiUser in the spec vs /api/me"
    );

    let pages = app
        .get("/api/pages")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .json();
    assert_eq!(
        keys(&pages[0]),
        documented(&spec, "ApiPage"),
        "ApiPage in the spec vs /api/pages"
    );

    // Every documented path exists.
    for path in keys(&spec["paths"]) {
        let status = app
            .get(format!("/api{path}"))
            .header("authorization", format!("Bearer {token}"))
            .await
            .status();
        assert!(status.is_success(), "/api{path} answered {status}");
    }

    Ok(())
}

#[laravel::test]
async fn api_docs_have_a_readable_page(app: Application) {
    app.get("/api/docs")
        .await
        .assert_inertia()
        .component("ApiDocs")
        .equals("spec.paths./me.get.x-ability", "profile:read");
}

#[laravel::test]
async fn api_1_tokens_are_shown_once_and_stored_hashed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let created = app
        .post("/settings/api-tokens")
        .acting_as(&user)
        .with_session(sudo())
        .form([("name", "CLI"), ("abilities[]", "profile:read")])
        .await;
    created.assert_redirect();

    let token = created
        .session("api_token_created")
        .and_then(|token| token.as_str())
        .expect("the plain token is flashed once")
        .to_owned();
    assert!(token.starts_with("cms_"));

    let record = PersonalAccessToken::first_where(PersonalAccessToken::user_id.eq(user.id))
        .await?
        .unwrap();
    assert_ne!(record.token_hash, token);

    app.get("/api/me")
        .header("authorization", format!("Bearer {}", token))
        .await
        .assert_ok()
        .assert_json_path("email", user.email.as_str());

    app.get("/api/pages")
        .header("authorization", format!("Bearer {}", token))
        .await
        .assert_forbidden();

    record.delete().await?;
    app.get("/api/me")
        .header("authorization", format!("Bearer {}", token))
        .await
        .assert_unauthorized();

    Ok(())
}

#[cfg(all(module = "accounts", module = "admin"))]
#[laravel::test]
async fn api_2_changing_a_password_revokes_api_tokens(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;
    token_for(&user).await?;

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", PASSWORD),
            ("password", "Another-Horse-43"),
            ("password_confirmation", "Another-Horse-43"),
        ])
        .await
        .assert_redirect();
    assert_eq!(tokens_of(&user).await?, 0);

    let admin = admin().await?;
    let customer = User::factory().create().await?;
    token_for(&customer).await?;

    app.put(format!("/admin/users/{}", customer.id))
        .acting_as(&admin)
        .with_session(sudo())
        .form([
            ("name", customer.name.as_str()),
            ("email", customer.email.as_str()),
            ("role", "user"),
            ("password", "Another-Horse-43"),
            ("password_confirmation", "Another-Horse-43"),
        ])
        .await
        .assert_redirect();
    assert_eq!(tokens_of(&customer).await?, 0);

    // Signing out other devices signs the API clients out too.
    let user = create!(User::factory() { password: PASSWORD }).await?;
    token_for(&user).await?;
    app.delete("/settings/sessions")
        .acting_as(&user)
        .form([("current_password", PASSWORD)])
        .await
        .assert_redirect();
    assert_eq!(tokens_of(&user).await?, 0);

    Ok(())
}

#[laravel::test]
async fn site_7_the_api_serves_the_site_of_its_host(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let user = User::factory().create().await?;
    create!(Page::factory().published() { slug: "shop-api", title: "Shop API", site_id: shop.id }).await?;
    create!(Page::factory().published() { slug: "main-api", title: "Main API" }).await?;

    let created = app
        .post("/settings/api-tokens")
        .acting_as(&user)
        .with_session(app::testing::sudo())
        .form([("name", "CLI"), ("abilities[]", "pages:read")])
        .await;
    let token = created
        .session("api_token_created")
        .and_then(|t| t.as_str().map(str::to_owned))
        .unwrap();

    let titles = |response: &laravel::testing::TestResponse| -> Vec<String> {
        response.json()["data"]
            .as_array()
            .or(response.json().as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|page| page["title"].as_str().unwrap_or_default().to_owned())
            .collect()
    };

    let shop_pages = app
        .get("/api/pages")
        .header("host", SHOP)
        .header("authorization", format!("Bearer {token}"))
        .await;
    shop_pages.assert_ok();
    assert_eq!(titles(&shop_pages), ["Shop API"]);

    let main_pages = app
        .get("/api/pages")
        .header("authorization", format!("Bearer {token}"))
        .await;
    assert_eq!(titles(&main_pages), ["Main API"]);

    Ok(())
}

/// GDPR-1 through the module's `personal_data`: token names are in the export, never their hashes.
#[cfg(module = "accounts")]
#[laravel::test]
async fn api_tokens_are_in_the_data_export(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(PersonalAccessToken {
        user_id: user.id,
        name: "Laptop",
        token_hash: "x",
        prefix: "p",
        abilities: "pages:read"
    })
    .await?;

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(sudo())
        .await;
    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    assert_eq!(data["modules"]["api"][0]["name"], "Laptop");
    assert!(!response.text().contains("token_hash"));

    Ok(())
}

fn switched_off() -> Application {
    app::testing::with_module("api", false).create()
}

#[laravel::test(app = switched_off)]
async fn api_switched_off_serves_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/api/pages").await.assert_not_found();
    app.get("/api/openapi.json").await.assert_not_found();
    app.get("/settings/api-tokens").acting_as(&user).await.assert_not_found();
    app.get("/api/version").await.assert_ok();

    Ok(())
}

/// IMP-2: staff viewing the site as a customer can't see or revoke the customer's tokens.
#[cfg(all(module = "accounts", module = "admin"))]
#[laravel::test]
async fn api_tokens_are_off_limits_while_impersonating(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = User::factory().create().await?;

    let issued = app
        .post(format!("/admin/users/{}/impersonate", customer.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await;
    let location = issued.headers().get("location").and_then(|v| v.to_str().ok()).unwrap().to_owned();
    let path = location[location.find("/impersonate/").unwrap()..].to_owned();
    let entered = app.get(&path).await;
    entered.assert_authenticated_as(&customer);

    app.get("/settings/api-tokens").with_cookies_from(&entered).await.assert_forbidden();

    Ok(())
}
