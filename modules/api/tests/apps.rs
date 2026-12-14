//! Apps staff register, which people connect on the consent screen and which then use the API as
//! them (API-20 to API-24).

use std::collections::HashMap;

use app::models::{AuditLog, Site, User};
use app::modules::oauth::models::{OauthClient, OauthConnection};
use app::modules::oauth::tokens::{self, Kind};
use app::testing::sudo;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cms_module_pages::models::Page;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::content::{admin, allow_writing, bearer};

const VERIFIER: &str = "a-long-enough-verifier-of-at-least-forty-three-characters";
const REDIRECT: &str = "https://editor.example/callback";

/// An app staff registered on the default site, allowed `scopes`.
async fn registered(scopes: &str) -> laravel::Result<OauthClient> {
    create!(OauthClient {
        client_id: "editor-app",
        name: "Editor",
        redirect_uris: json!([REDIRECT]).to_string(),
        site_id: Some(1),
        scopes: Some(scopes.to_owned()),
    })
    .await
}

/// The site's address as apps see it.
async fn issuer(app: &Application) -> String {
    app.get("/.well-known/oauth-authorization-server").await.assert_ok().json()["issuer"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// What the app sends to the consent screen, for the API.
async fn authorization(app: &Application, client_id: &str, scope: &str) -> Value {
    json!({
        "response_type": "code",
        "client_id": client_id,
        "redirect_uri": REDIRECT,
        "code_challenge": URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER.as_bytes())),
        "code_challenge_method": "S256",
        "state": "s",
        "scope": scope,
        "resource": format!("{}/api/v1", issuer(app).await),
    })
}

fn query(asked: &Value) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(asked.as_object().unwrap().iter().map(|(key, value)| (key.clone(), value.as_str().unwrap().to_owned())))
        .finish()
}

/// `user` approves the app for `scope`, ticking `allowed`; then the app trades the code for an
/// access token.
async fn connect(app: &Application, user: &User, client_id: &str, scope: &str, allowed: &[&str]) -> String {
    let mut decision = authorization(app, client_id, scope).await;
    decision["approve"] = json!(true);
    decision["allowed"] = json!(allowed);
    let response = app.post("/oauth/authorize").acting_as(user).with_session(sudo()).json(decision).await;
    response.assert_redirect_contains(&format!("{REDIRECT}?code="));
    let location = url::Url::parse(response.header("location").unwrap()).unwrap();
    let returned: HashMap<_, _> = location.query_pairs().into_owned().collect();

    let resource = format!("{}/api/v1", issuer(app).await);
    let tokens = app
        .post("/api/oauth/token")
        .form([
            ("grant_type", "authorization_code"),
            ("code", returned["code"].as_str()),
            ("redirect_uri", REDIRECT),
            ("client_id", client_id),
            ("code_verifier", VERIFIER),
            ("resource", resource.as_str()),
        ])
        .await
        .assert_ok()
        .json();
    tokens["access_token"].as_str().unwrap().to_owned()
}

/// API-20: staff with `api.manage` register apps for their site: a name, exact redirect addresses
/// and the scopes it may ask for. Unsafe addresses and unknown scopes are refused.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_20_staff_register_apps(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    app.post("/admin/api/apps")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "name": "Editor", "redirect_uris": ["javascript:alert(1)"], "scopes": ["pages:read", "nope:read"] }))
        .await
        .assert_invalid(&["redirect_uris", "scopes"]);
    app.post("/admin/api/apps")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "name": "Editor", "redirect_uris": [REDIRECT, REDIRECT], "scopes": ["pages:write", "pages:read"] }))
        .await
        .assert_redirect();

    let client = OauthClient::first_where(OauthClient::name.eq("Editor")).await?.expect("registered");
    assert_eq!(client.site_id, Some(1));
    assert_eq!(client.registered_by, Some(admin.id));
    assert_eq!(client.redirects(), vec![REDIRECT]);
    assert_eq!(client.allowed_scopes(), vec!["pages:read", "pages:write"]);

    app.get("/admin/api")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("apps.0.name", "Editor")
        .equals("apps.0.clientId", client.client_id.as_str());

    let entry = AuditLog::first_where(AuditLog::event.eq("api_app.registered")).await?.expect("audited");
    assert_eq!(entry.description, "Registered the app “Editor”");

    // An editor without api.manage can't register one.
    let editor = User::factory().editor().with_two_factor().create().await?;
    app.post("/admin/api/apps")
        .acting_as(&editor)
        .with_session(sudo())
        .json(json!({ "name": "Mine", "redirect_uris": [REDIRECT], "scopes": ["pages:read"] }))
        .await
        .assert_forbidden();

    Ok(())
}

/// API-21: someone approves a registered app on the consent screen, reading comes with it and
/// writing only when ticked, and its access token then works on the API as them, audited with the
/// app's name. Retries with an Idempotency-Key are the connection's own.
#[laravel::test]
async fn api_21_apps_use_the_api_as_the_person_who_connected_them(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let client = registered("profile:read pages:read pages:write").await?;
    allow_writing(&["pages"], &[]).await?;

    let asked = authorization(&app, &client.client_id, "pages:read pages:write").await;
    app.get(format!("/oauth/authorize?{}", query(&asked)))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .component("oauth/Authorize")
        .equals("app", "Editor")
        .equals("registered", true)
        .equals("consent.scopes.0.key", "pages:read")
        .equals("consent.scopes.0.optional", false)
        .equals("consent.scopes.1.key", "pages:write")
        .equals("consent.scopes.1.optional", true);

    let reads = connect(&app, &admin, &client.client_id, "pages:read pages:write", &[]).await;
    assert!(reads.starts_with("cms_oauth_a_"));
    app.get("/api/v1/content/page").header("authorization", bearer(&reads)).await.assert_ok();
    app.post("/api/v1/content/page")
        .header("authorization", bearer(&reads))
        .json(json!({ "title": "From the app", "body": "Hi" }))
        .await
        .assert_forbidden()
        .assert_json_path("detail", "This token doesn't have the pages:write scope.");

    let writes = connect(&app, &admin, &client.client_id, "pages:read pages:write", &["pages:write"]).await;
    let send = || {
        app.post("/api/v1/content/page")
            .header("authorization", bearer(&writes))
            .header("idempotency-key", "app-retry-1")
            .json(json!({ "title": "From the app", "body": "Hi" }))
    };
    send().await.assert_created();
    send().await.assert_created().assert_header("idempotent-replayed", "true");
    assert_eq!(Page::query().filter(Page::title.eq("From the app")).count().await?, 1);

    let entry = AuditLog::query()
        .filter(AuditLog::actor_id.eq(Some(admin.id)))
        .order_by(AuditLog::id.desc())
        .first()
        .await?
        .expect("the write is audited");
    assert_eq!(entry.properties.unwrap()["via"], "API (Editor)");

    // Connecting again replaced what the connection holds; it's one connection.
    assert_eq!(
        OauthConnection::query()
            .filter(OauthConnection::oauth_client_id.eq(Some(client.id)))
            .count()
            .await?,
        1
    );

    Ok(())
}

/// API-22: only apps staff registered on this site use the API. An app that registered itself,
/// or one registered on another site, gets a refusal on the consent screen, and its tokens don't
/// work here.
#[laravel::test]
async fn api_22_only_apps_registered_here_use_the_api(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let itself = app
        .post("/api/oauth/register")
        .json(json!({ "client_name": "Stranger", "redirect_uris": [REDIRECT] }))
        .await
        .assert_status(201)
        .json()["client_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let asked = authorization(&app, &itself, "pages:read").await;
    app.get(format!("/oauth/authorize?{}", query(&asked)))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("problem", "Only apps this site's staff registered can use the API.");

    let shop = create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    let elsewhere = create!(OauthClient {
        client_id: "shop-app",
        name: "Shop app",
        redirect_uris: json!([REDIRECT]).to_string(),
        site_id: Some(shop.id),
        scopes: Some("pages:read".to_owned()),
    })
    .await?;
    let asked = authorization(&app, &elsewhere.client_id, "pages:read").await;
    app.get(format!("/oauth/authorize?{}", query(&asked)))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("problem", "This app isn't registered here. Start connecting again from the app.");

    // Tokens of either, however they came about, aren't let in.
    let stranger = OauthClient::first_where(OauthClient::client_id.eq(itself.as_str())).await?.unwrap();
    for client in [&stranger, &elsewhere] {
        let connection = create!(OauthConnection {
            user_id: admin.id,
            oauth_client_id: Some(client.id),
            site_id: 1,
            name: client.name.as_str(),
            scopes: "pages:read",
        })
        .await?;
        let token = tokens::issue(&connection, Kind::Access, None).await?;
        app.get("/api/v1/content/page")
            .header("authorization", bearer(&token))
            .await
            .assert_unauthorized();
    }

    Ok(())
}

/// API-23: staff narrow what an app may ask for, which takes effect on its tokens at once,
/// disconnect everyone from it, or remove it.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_23_staff_narrow_disconnect_or_remove_apps(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let client = registered("profile:read pages:read").await?;
    let token = connect(&app, &admin, &client.client_id, "profile:read pages:read", &[]).await;
    app.get("/api/v1/content/page").header("authorization", bearer(&token)).await.assert_ok();

    app.put(format!("/admin/api/apps/{}", client.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "name": "Editor", "redirect_uris": [REDIRECT], "scopes": ["profile:read"] }))
        .await
        .assert_redirect();
    app.get("/api/v1/content/page")
        .header("authorization", bearer(&token))
        .await
        .assert_forbidden();
    app.get("/api/v1/me").header("authorization", bearer(&token)).await.assert_ok();

    app.delete(format!("/admin/api/apps/{}/connections", client.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();
    app.get("/api/v1/me")
        .header("authorization", bearer(&token))
        .await
        .assert_unauthorized();
    assert!(OauthClient::find(client.id).await?.is_some(), "the app stays registered");

    app.delete(format!("/admin/api/apps/{}", client.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();
    assert!(OauthClient::find(client.id).await?.is_none());
    for event in ["api_app.updated", "api_app.disconnected_all", "api_app.removed"] {
        assert!(AuditLog::query().filter(AuditLog::event.eq(event)).exists().await?, "{event}");
    }

    Ok(())
}

/// API-24: people see the apps they connected under Settings → API tokens and disconnect them;
/// nobody else can.
#[laravel::test]
async fn api_24_people_disconnect_their_apps(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let client = registered("profile:read pages:read").await?;
    let token = connect(&app, &admin, &client.client_id, "pages:read", &[]).await;

    app.get("/settings/api-tokens")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("apps.0.name", "Editor")
        .equals("apps.0.scopes.0", "pages:read");

    let connection = OauthConnection::first_where(OauthConnection::user_id.eq(admin.id)).await?.unwrap();
    let someone = User::factory().create().await?;
    app.delete(format!("/settings/connected-apps/{}", connection.id))
        .acting_as(&someone)
        .await
        .assert_not_found();

    app.delete(format!("/settings/connected-apps/{}", connection.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.get("/api/v1/content/page")
        .header("authorization", bearer(&token))
        .await
        .assert_unauthorized();

    Ok(())
}

/// Apps that get a 401 learn where to sign in (RFC 9728).
#[laravel::test]
async fn api_apps_discover_where_to_sign_in(app: Application) {
    app.get("/api/v1/me")
        .await
        .assert_unauthorized()
        .assert_header_contains("www-authenticate", "/.well-known/oauth-protected-resource/api/v1");

    let resource = app.get("/.well-known/oauth-protected-resource/api/v1").await.assert_ok().json();
    assert!(resource["resource"].as_str().unwrap().ends_with("/api/v1"));
    assert!(resource["scopes_supported"].as_array().unwrap().contains(&json!("pages:write")));

    let discovery = app.get("/.well-known/oauth-authorization-server").await.assert_ok().json();
    assert!(discovery["scopes_supported"].as_array().unwrap().contains(&json!("pages:read")));
}

#[laravel::test]
async fn api_app_audit_entries_have_a_japanese_pattern(_app: Application) {
    for description in [
        "Registered the app “Editor”",
        "Changed the app “Editor”",
        "Removed the app “Editor”",
        "Disconnected everyone from the app “Editor”",
        "Disconnected the app “Editor”",
    ] {
        assert_ne!(app::support::i18n::translate("ja", description), description);
    }
}
