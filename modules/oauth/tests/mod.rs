//! The OAuth server on its own: which server a sign-in is for, and tokens that stay bound to it.
//! The whole sign-in through an AI assistant is in the mcp module's tests.

use app::models::User;
use app::modules::oauth::hooks::servers;
use app::modules::oauth::models::OauthClient;
use app::testing::sudo;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

const VERIFIER: &str = "a-long-enough-verifier-of-at-least-forty-three-characters";
const REDIRECT: &str = "https://app.example/callback";

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

async fn register(app: &Application) -> String {
    app.post("/api/oauth/register")
        .json(json!({ "client_name": "Editor", "redirect_uris": [REDIRECT] }))
        .await
        .assert_status(201)
        .json()["client_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// What the app sends to the consent screen, for `resource` when given.
fn authorization(client_id: &str, resource: Option<String>) -> Value {
    let mut asked = json!({
        "response_type": "code",
        "client_id": client_id,
        "redirect_uri": REDIRECT,
        "code_challenge": URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER.as_bytes())),
        "code_challenge_method": "S256",
        "state": "s",
    });
    if let Some(resource) = resource {
        asked["resource"] = json!(resource);
    }
    asked
}

/// The site's address as apps see it.
async fn issuer(app: &Application) -> String {
    app.get("/.well-known/oauth-authorization-server")
        .await
        .assert_ok()
        .json()["issuer"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// OAUTH-1: the discovery document lists the token endpoints under `/api/oauth` and the scopes of
/// every switched-on server that takes these tokens.
#[laravel::test]
async fn oauth_1_discovery_lists_every_servers_scopes(app: Application) {
    let document = app.get("/.well-known/oauth-authorization-server").await.assert_ok().json();
    let issuer = document["issuer"].as_str().unwrap();
    assert_eq!(document["token_endpoint"], format!("{issuer}/api/oauth/token"));
    assert_eq!(document["authorization_endpoint"], format!("{issuer}/oauth/authorize"));

    let listed: Vec<&str> = document["scopes_supported"]
        .as_array()
        .unwrap()
        .iter()
        .map(|scope| scope.as_str().unwrap())
        .collect();
    for server in servers() {
        for scope in server.oauth_scopes() {
            assert!(listed.contains(&scope), "{scope} is listed");
        }
    }
}

/// OAUTH-2: a sign-in names the server it's for (RFC 8707). One that names another site, or a path
/// no server is at, goes back with `invalid_target` to an app staff registered. An app that
/// registered itself gets a page instead: anyone can register one, so its address isn't one to send
/// people to unasked.
#[laravel::test]
async fn oauth_2_a_sign_in_for_no_server_here_is_refused(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let client_id = register(&app).await;
    let issuer = issuer(&app).await;
    create!(OauthClient {
        client_id: "staff-app",
        name: "Staff app",
        redirect_uris: json!([REDIRECT]).to_string(),
        site_id: Some(1),
        scopes: Some("pages:read".to_owned()),
    })
    .await?;

    for resource in ["https://elsewhere.example/api/mcp".to_owned(), format!("{issuer}/api/nothing")] {
        let mut decision = authorization("staff-app", Some(resource.clone()));
        decision["approve"] = json!(true);
        app.post("/oauth/authorize")
            .acting_as(&admin)
            .with_session(sudo())
            .json(decision)
            .await
            .assert_redirect_contains(&format!("{REDIRECT}?error=invalid_target"));

        let mut decision = authorization(&client_id, Some(resource.clone()));
        decision["approve"] = json!(true);
        app.post("/oauth/authorize")
            .acting_as(&admin)
            .with_session(sudo())
            .json(decision)
            .await
            .assert_status(400);
    }

    // Nor does a malformed request send anyone to a self-registered app's address.
    let mut asked = authorization(&client_id, None);
    asked["response_type"] = json!("token");
    let query: String = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(asked.as_object().unwrap().iter().map(|(key, value)| (key.clone(), value.as_str().unwrap().to_owned())))
        .finish();
    app.get(format!("/oauth/authorize?{query}"))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals(
            "problem",
            "The app asked to connect in a way this site doesn't accept. Start connecting again from the app.",
        );

    Ok(())
}

/// OAUTH-3: a code is for the server the sign-in named; trading it for tokens for another server
/// fails, and a token works only on the server its connection's scopes are for.
#[cfg(module = "mcp")]
#[laravel::test]
async fn oauth_3_tokens_stay_bound_to_their_server(app: Application) -> laravel::Result<()> {
    use app::modules::oauth::models::OauthConnection;
    use app::modules::oauth::tokens::{self, Kind};

    let admin = admin().await?;
    let client_id = register(&app).await;
    let issuer = issuer(&app).await;

    let mut decision = authorization(&client_id, Some(format!("{issuer}/api/mcp")));
    decision["approve"] = json!(true);
    let response = app.post("/oauth/authorize").acting_as(&admin).with_session(sudo()).json(decision).await;
    let location = url::Url::parse(response.header("location").unwrap()).unwrap();
    let code = location
        .query_pairs()
        .find(|(key, _)| key == "code")
        .map(|(_, code)| code.into_owned())
        .expect("a code");

    let other = format!("{issuer}/api/v1");
    app.post("/api/oauth/token")
        .form([
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", REDIRECT),
            ("client_id", client_id.as_str()),
            ("code_verifier", VERIFIER),
            ("resource", other.as_str()),
        ])
        .await
        .assert_bad_request()
        .assert_json_path("error", "invalid_target");

    // A connection with no MCP scope, such as one for the API's apps, gets nothing from MCP.
    let elsewhere = create!(OauthConnection {
        user_id: admin.id,
        site_id: 1,
        name: "Elsewhere",
        scopes: "pages:read",
    })
    .await?;
    let token = tokens::issue(&elsewhere, Kind::Access, None).await?;
    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await
        .assert_unauthorized();

    Ok(())
}

/// Pruning deletes apps that registered themselves and that nobody connected within a day, never
/// apps staff registered.
#[laravel::test]
async fn oauth_pruning_keeps_apps_staff_registered(app: Application) -> laravel::Result<()> {
    let unused = register(&app).await;
    let registered = create!(OauthClient {
        client_id: "staff-app",
        name: "Staff app",
        redirect_uris: json!([REDIRECT]).to_string(),
        site_id: Some(1),
        scopes: Some("pages:read".to_owned()),
    })
    .await?;

    app.travel(2.days());
    app.command("oauth:prune").await.assert_successful();

    assert!(OauthClient::first_where(OauthClient::client_id.eq(unused.as_str())).await?.is_none());
    assert!(OauthClient::find(registered.id).await?.is_some());
    Ok(())
}

#[laravel::test]
async fn oauth_audit_entries_have_a_japanese_pattern(_app: Application) {
    for description in [
        "Connected the app “Editor”",
        "Disconnected “Editor”: a refresh token was used twice",
    ] {
        assert_ne!(app::support::i18n::translate("ja", description), description);
    }
}
