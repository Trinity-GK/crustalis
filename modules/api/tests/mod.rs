//! The api module: personal access tokens, the token-authenticated endpoints, and their OpenAPI
//! document and reference page.

// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

mod apps;
mod comments;
mod content;
mod integrations;
mod media;
mod writes;

use app::models::{AuditLog, Site, User};
use app::modules::api::guard::grants;
use app::modules::api::models::PersonalAccessToken;
use app::modules::api::settings::ApiSettings;
use app::testing::{staff_with, sudo};
use cms_module_pages::models::Page;
use app::support::fingerprint;
use laravel::db::{self, values};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;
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
    // Staff, who may also read drafts through /v1/content.
    let user = admin().await?;
    let page = create!(Page::factory().published() { slug: "hello", excerpt: "Hi" }).await?;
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

    let item = app
        .get(format!("/api/v1/content/page/{}", page.id))
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .json();
    assert_eq!(keys(&item), documented(&spec, "ContentItem"), "ContentItem vs a read item");
    let list = app
        .get("/api/v1/content/page")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .json();
    assert_eq!(keys(&list), documented(&spec, "ContentList"), "ContentList vs a list");
    assert_eq!(keys(&list["items"][0]), documented(&spec, "ContentSummary"), "ContentSummary vs a listed item");

    // A token for every endpoint that reads, and for uploads.
    content::allow_writing(&["comments", "media"], &[]).await?;
    let token = content::token(
        &user,
        "Everything",
        &["profile:read", "pages:read", "comments:moderate", "media:write"],
    )
    .await?;

    let file = app
        .post("/api/v1/media")
        .header("authorization", format!("Bearer {token}"))
        .attach("file", Attachment::fake_image("photo.png", 40, 20))
        .await
        .assert_status(201)
        .json();
    assert_eq!(keys(&file), documented(&spec, "MediaFile"), "MediaFile vs an upload");

    // Every documented path that reads answers, and every operation names its scope.
    for path in keys(&spec["paths"]) {
        let operations = &spec["paths"][&path];
        for (method, operation) in operations.as_object().unwrap() {
            assert!(
                path == "/version" || operation["x-scope"].is_string(),
                "{method} {path} names no scope"
            );
        }
        if operations.get("get").is_none() {
            continue;
        }
        let url = path.replace("{type}", "page").replace("{id}", &page.id.to_string());
        let status = app
            .get(format!("/api{url}"))
            .header("authorization", format!("Bearer {token}"))
            .await
            .status();
        assert!(status.is_success(), "/api{url} answered {status}");
    }

    Ok(())
}

#[laravel::test]
async fn api_docs_have_a_readable_page(app: Application) {
    app.get("/api/docs")
        .await
        .assert_inertia()
        .component("ApiDocs")
        .equals("spec.paths./v1/me.get.x-scope", "profile:read");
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

/// API-9: a token works on the site it was made on, and answers about that site.
#[laravel::test]
async fn site_7_the_api_serves_the_site_of_its_host(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let user = User::factory().create().await?;
    create!(Page::factory().published() { slug: "shop-api", title: "Shop API", site_id: shop.id }).await?;
    create!(Page::factory().published() { slug: "main-api", title: "Main API" }).await?;

    let made_on = |host: &'static str| {
        let app = &app;
        let user = &user;
        async move {
            app.post("/settings/api-tokens")
                .header("host", host)
                .acting_as(user)
                .with_session(sudo())
                .form([("name", "CLI"), ("abilities[]", "pages:read")])
                .await
                .session("api_token_created")
                .and_then(|t| t.as_str().map(str::to_owned))
                .unwrap()
        }
    };
    let titles = |response: &laravel::testing::TestResponse| -> Vec<String> {
        response
            .json()
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|page| page["title"].as_str().unwrap_or_default().to_owned())
            .collect()
    };

    let shop_token = made_on(SHOP).await;
    let shop_pages = app
        .get("/api/v1/pages")
        .header("host", SHOP)
        .header("authorization", format!("Bearer {shop_token}"))
        .await;
    shop_pages.assert_ok();
    assert_eq!(titles(&shop_pages), ["Shop API"]);

    // A token made on one site is no key to another.
    app.get("/api/v1/pages")
        .header("authorization", format!("Bearer {shop_token}"))
        .await
        .assert_unauthorized();

    let main_token = made_on("localhost").await;
    let main_pages = app
        .get("/api/v1/pages")
        .header("authorization", format!("Bearer {main_token}"))
        .await;
    assert_eq!(titles(&main_pages), ["Main API"]);
    app.get("/api/v1/pages")
        .header("host", SHOP)
        .header("authorization", format!("Bearer {main_token}"))
        .await
        .assert_unauthorized();

    // One made before 2.1 has no site, and works on every site as it did.
    db::table("personal_access_tokens")
        .filter(db::col("token_hash").eq(fingerprint::sha256(&main_token)))
        .update(values! { site_id: None::<i64> })
        .await?;
    app.get("/api/v1/pages")
        .header("host", SHOP)
        .header("authorization", format!("Bearer {main_token}"))
        .await
        .assert_ok();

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

async fn bearer(app: &Application, user: &User, abilities: &[&str], expires_in_days: Option<&str>) -> laravel::testing::TestResponse {
    let mut form: Vec<(&str, &str)> = vec![("name", "Script")];
    form.extend(abilities.iter().map(|ability| ("abilities[]", *ability)));
    if let Some(days) = expires_in_days {
        form.push(("expires_in_days", days));
    }
    app.post("/settings/api-tokens")
        .acting_as(user)
        .with_session(sudo())
        .form(form)
        .await
}

/// API-4: errors are problem details, so clients read one shape for every failure.
#[laravel::test]
async fn api_4_errors_are_problem_details(app: Application) -> laravel::Result<()> {
    let missing = app.get("/api/v1/me").await;
    missing
        .assert_unauthorized()
        .assert_header("content-type", "application/problem+json")
        .assert_header_contains("www-authenticate", "Bearer resource_metadata=")
        .assert_json_path("type", "about:blank")
        .assert_json_path("title", "Unauthorized")
        .assert_json_path("status", 401);

    let user = User::factory().create().await?;
    let created = bearer(&app, &user, &["profile:read"], None).await;
    let token = created.session("api_token_created").and_then(|t| t.as_str().map(str::to_owned)).unwrap();
    let refused = app
        .get("/api/v1/pages")
        .header("authorization", format!("Bearer {token}"))
        .await;
    refused
        .assert_forbidden()
        .assert_header("content-type", "application/problem+json")
        .assert_json_path("status", 403)
        .assert_json_path("detail", "This token doesn't have the pages:read scope.");

    // Answers that worked are untouched, and the paths from before 2.1 still answer.
    app.get("/api/me")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .assert_header("content-type", "application/json");

    Ok(())
}

/// API-5: nothing can write until staff let the API write, and then only for the roles they chose;
/// a token that writes must expire within the site's limit.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_5_write_scopes_wait_for_staff(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let offered = |app: &Application, user: &User| {
        let request = app.get("/settings/api-tokens").acting_as(user);
        async move {
            let page = request.await;
            let inertia = page.assert_inertia();
            inertia.component("settings/ApiTokens");
            inertia
                .prop("scopes")
                .and_then(|scopes| scopes.as_array())
                .expect("the scopes offered")
                .iter()
                .map(|scope| scope["key"].as_str().unwrap().to_owned())
                .collect::<Vec<String>>()
        }
    };

    assert_eq!(offered(&app, &admin).await, ["profile:read", "pages:read"]);
    bearer(&app, &admin, &["pages:write"], Some("30")).await.assert_invalid(&["abilities"]);

    app.put("/admin/api")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "writing": true, "resources": ["pages"], "write_roles": ["admin"], "max_days": 30, "max_tokens": 10 }))
        .await
        .assert_redirect();
    let settings = ApiSettings::of_site().await?;
    assert!(settings.may_write("pages"));
    assert!(!settings.may_write("media"));
    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("api.settings_updated"))
            .first()
            .await?
            .is_some_and(|entry| entry.description == "Let the API write to pages")
    );

    let scopes = offered(&app, &admin).await;
    assert!(["pages:write", "pages:publish", "pages:delete"].iter().all(|scope| scopes.iter().any(|s| s == scope)));

    // A role staff didn't choose still only reads, even with the permission to edit pages.
    let editor = staff_with(&["pages.edit"]).await?;
    assert!(!offered(&app, &editor).await.iter().any(|scope| scope == "pages:write"));

    bearer(&app, &admin, &["pages:write"], None).await.assert_invalid(&["expires_in_days"]);
    bearer(&app, &admin, &["pages:write"], Some("31")).await.assert_invalid(&["expires_in_days"]);
    bearer(&app, &admin, &["pages:write"], Some("30")).await.assert_redirect();
    let made = PersonalAccessToken::first_where(PersonalAccessToken::user_id.eq(admin.id)).await?.unwrap();
    assert!(made.can("pages:write"));
    assert!(made.expires_at.is_some());

    Ok(())
}

/// API-6: the settings screen is for staff with `api.manage`, asks for the password again, and
/// refuses what can't work.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_6_staff_with_the_permission_set_what_the_api_may_do(app: Application) -> laravel::Result<()> {
    let manager = staff_with(&["admin.access", "api.manage"]).await?;
    let editor = staff_with(&["admin.access", "pages.edit"]).await?;

    app.get("/admin/api").acting_as(&manager).await.assert_redirect_to("/confirm-password");
    app.get("/admin/api")
        .acting_as(&manager)
        .with_session(sudo())
        .await
        .assert_inertia()
        .component("admin/api/Index")
        .equals("settings.writing", false)
        .equals("settings.maxDays", 90)
        .satisfies("resources", |resources: Vec<String>| resources.contains(&"pages".to_owned()));
    app.get("/admin/api").await.assert_redirect_to("/login");
    app.get("/admin/api").acting_as(&editor).await.assert_forbidden();

    let save = |body: serde_json::Value| app.put("/admin/api").acting_as(&manager).with_session(sudo()).json(body);
    // Without a recent password, turning writing on waits for one.
    app.put("/admin/api")
        .acting_as(&manager)
        .json(json!({ "writing": true, "resources": ["pages"], "write_roles": ["admin"], "max_days": 30, "max_tokens": 10 }))
        .await
        .assert_status(423);
    assert!(!ApiSettings::of_site().await?.writing);

    save(json!({ "writing": true, "resources": ["nothing"], "write_roles": ["admin"], "max_days": 30, "max_tokens": 10 }))
        .await
        .assert_invalid(&["resources"]);
    save(json!({ "writing": true, "resources": ["pages"], "write_roles": ["nobody"], "max_days": 30, "max_tokens": 10 }))
        .await
        .assert_invalid(&["write_roles"]);
    save(json!({ "writing": true, "resources": [], "write_roles": [], "max_days": 0, "max_tokens": 1000 }))
        .await
        .assert_invalid(&["max_days", "max_tokens"]);

    save(json!({ "writing": false, "resources": ["pages", "pages"], "write_roles": ["admin"], "max_days": 7, "max_tokens": 1 }))
        .await
        .assert_redirect();
    let settings = ApiSettings::of_site().await?;
    assert_eq!(settings.resources, ["pages"]);
    assert!(!settings.may_write("pages"), "writing off stops every write");

    // The limit on tokens is the site's.
    let user = User::factory().create().await?;
    bearer(&app, &user, &["profile:read"], None).await.assert_redirect();
    bearer(&app, &user, &["profile:read"], None).await.assert_invalid(&["name"]);

    Ok(())
}

/// API-7: staff revoke anyone's token that works on their site, and no other.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_7_staff_revoke_tokens_on_their_site(app: Application) -> laravel::Result<()> {
    let manager = admin().await?;
    let user = User::factory().create().await?;
    shop().await?;
    bearer(&app, &user, &["profile:read"], None).await.assert_redirect();
    app.post("/settings/api-tokens")
        .header("host", SHOP)
        .acting_as(&user)
        .with_session(sudo())
        .form([("name", "Shop script")])
        .await
        .assert_redirect();
    let here = PersonalAccessToken::first_where(PersonalAccessToken::name.eq("Script")).await?.unwrap();
    let there = PersonalAccessToken::first_where(PersonalAccessToken::name.eq("Shop script")).await?.unwrap();

    app.get("/admin/api")
        .acting_as(&manager)
        .with_session(sudo())
        .await
        .assert_inertia()
        .satisfies("tokens", |tokens: Vec<serde_json::Value>| {
            tokens.len() == 1 && tokens[0]["name"] == "Script" && tokens[0].get("token_hash").is_none()
        });

    app.delete(format!("/admin/api/tokens/{}", there.id))
        .acting_as(&manager)
        .with_session(sudo())
        .await
        .assert_not_found();
    app.delete(format!("/admin/api/tokens/{}", here.id))
        .acting_as(&manager)
        .with_session(sudo())
        .await
        .assert_redirect();

    assert!(PersonalAccessToken::find(here.id).await?.is_none());
    assert!(PersonalAccessToken::find(there.id).await?.is_some());
    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("api_token.revoked"))
            .first()
            .await?
            .is_some_and(|entry| entry.actor_id == Some(manager.id))
    );

    Ok(())
}

/// API-8: the wildcard tokens could hold before 2.1 reads everything and writes nothing.
#[test]
fn api_8_the_old_wildcard_only_reads() {
    let wildcard = vec!["*".to_owned()];
    assert!(grants(&wildcard, "pages:read"));
    assert!(grants(&wildcard, "profile:read"));
    assert!(!grants(&wildcard, "pages:write"));
    assert!(!grants(&wildcard, "pages:publish"));
    assert!(grants(&["pages:write".to_owned()], "pages:write"));
}

/// I18N-8 for the module's audit entries: each has a Japanese pattern.
#[laravel::test]
async fn api_audit_entries_have_a_japanese_pattern(_app: Application) {
    for description in [
        "Let the API write to pages, examples",
        "Turned on writing through the API, to nothing yet",
        "Stopped the API writing",
        "Changed the API settings",
        "Revoked someone's API token “CLI”",
    ] {
        assert_ne!(app::support::i18n::translate("ja", description), description);
    }
}
