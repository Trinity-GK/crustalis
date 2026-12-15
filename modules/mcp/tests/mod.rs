//! The mcp module: the MCP server at /api/mcp, OAuth 2.1 sign-in for AI apps, and personal tokens
//! under Settings → AI assistants.

use app::models::{AuditLog, Site, User};
#[cfg(module = "pages")]
use cms_module_pages::models::Page;
use app::modules::mcp::scopes;
use app::modules::oauth::models::{OauthClient, OauthConnection, OauthToken};
use app::modules::oauth::tokens::{self, Kind};
use app::testing::{sudo, with_module};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

const VERIFIER: &str = "a-long-enough-verifier-of-at-least-forty-three-characters";
const REDIRECT: &str = "https://assistant.example/api/mcp/auth_callback";
const PASSWORD: &str = "Correct-Horse-42";

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

/// A personal token for `user`; `write` lets it change things.
async fn token(user: &User, write: bool) -> laravel::Result<String> {
    let connection = create!(OauthConnection {
        user_id: user.id,
        site_id: 1,
        name: "Desk Assistant",
        scopes: scopes::normalize(write),
    })
    .await?;
    tokens::issue(&connection, Kind::Personal, None).await
}

async fn rpc(app: &Application, token: &str, method: &str, params: Value) -> Value {
    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
        .await
        .assert_ok()
        .json()
}

fn tool_names(list: &Value) -> Vec<String> {
    list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

async fn register(app: &Application) -> String {
    app.post("/api/oauth/register")
        .json(json!({ "client_name": "Assistant", "redirect_uris": [REDIRECT] }))
        .await
        .assert_status(201)
        .json()["client_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn authorization(client_id: &str) -> Value {
    json!({
        "response_type": "code",
        "client_id": client_id,
        "redirect_uri": REDIRECT,
        "code_challenge": challenge(VERIFIER),
        "code_challenge_method": "S256",
        "state": "xyz",
        "scope": "mcp:read mcp:write",
    })
}

/// Signs `user` in through the consent screen and returns the code the app gets back.
async fn approve(app: &Application, user: &User, client_id: &str, write: bool) -> String {
    let mut decision = authorization(client_id);
    decision["approve"] = json!(true);
    decision["allowed"] = json!(if write { vec!["mcp:write"] } else { vec![] });
    let response = app.post("/oauth/authorize").acting_as(user).with_session(sudo()).json(decision).await;
    response.assert_redirect_contains("https://assistant.example/api/mcp/auth_callback?code=");
    let location = url::Url::parse(response.header("location").unwrap()).unwrap();
    let query: std::collections::HashMap<_, _> = location.query_pairs().into_owned().collect();
    assert_eq!(query["state"], "xyz");
    query["code"].clone()
}

async fn exchange(app: &Application, client_id: &str, code: &str, verifier: &str) -> laravel::testing::TestResponse {
    app.post("/api/oauth/token")
        .form([
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", REDIRECT),
            ("client_id", client_id),
            ("code_verifier", verifier),
        ])
        .await
}

#[laravel::test]
async fn mcp_1_apps_discover_where_to_sign_in(app: Application) {
    app.post("/api/mcp")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }))
        .await
        .assert_unauthorized()
        .assert_header_contains("www-authenticate", "/.well-known/oauth-protected-resource/api/mcp");

    let resource = app.get("/.well-known/oauth-protected-resource/api/mcp").await.assert_ok().json();
    assert!(resource["resource"].as_str().unwrap().ends_with("/api/mcp"));

    app.get("/.well-known/oauth-authorization-server")
        .await
        .assert_ok()
        .assert_json_path("code_challenge_methods_supported", json!(["S256"]))
        .assert_json_path("token_endpoint_auth_methods_supported", json!(["none"]));
}

#[cfg(module = "pages")]
#[laravel::test]
async fn mcp_2_an_assistant_works_with_the_cms_as_its_person(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let token = token(&admin, true).await?;

    let hello = rpc(&app, &token, "initialize", json!({ "protocolVersion": "2025-06-18" })).await;
    assert_eq!(hello["result"]["protocolVersion"], "2025-06-18");
    assert!(tool_names(&rpc(&app, &token, "tools/list", json!({})).await).contains(&"content_create".to_owned()));

    let created = rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "content_create", "arguments": { "type": "page", "title": "From an assistant", "body": "Hello" } }),
    )
    .await;
    assert_eq!(created["result"]["isError"], false, "{created}");
    let page = Page::first_where(Page::title.eq("From an assistant")).await?.expect("the page was created");
    assert_eq!(page.status, cms_module_pages::models::PageStatus::Draft);

    let entry = AuditLog::query()
        .filter(AuditLog::actor_id.eq(admin.id))
        .order_by(AuditLog::id.desc())
        .first()
        .await?
        .expect("the change was audited");
    assert_eq!(entry.properties.unwrap()["via"], "AI assistant (Desk Assistant)");

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test]
async fn mcp_3_read_only_connections_cant_change_anything(app: Application) -> laravel::Result<()> {
    let token = token(&admin().await?, false).await?;

    let names = tool_names(&rpc(&app, &token, "tools/list", json!({})).await);
    assert!(names.contains(&"content_list".to_owned()));
    assert!(!names.iter().any(|name| name == "content_create" || name == "content_trash"));

    let refused = rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "content_create", "arguments": { "type": "page", "title": "Nope" } }),
    )
    .await;
    assert_eq!(refused["result"]["isError"], true);
    assert!(Page::first_where(Page::title.eq("Nope")).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn mcp_4_customers_get_no_tools(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let token = token(&customer, true).await?;

    assert!(tool_names(&rpc(&app, &token, "tools/list", json!({})).await).is_empty());

    app.post("/settings/ai-assistants")
        .acting_as(&customer)
        .with_session(sudo())
        .json(json!({ "name": "Mine", "expires_in_days": 30 }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn mcp_5_staff_create_and_revoke_personal_tokens(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.post("/settings/ai-assistants")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "name": "Desk Assistant", "write": true, "expires_in_days": 30 }))
        .await
        .assert_redirect();
    let connection = OauthConnection::first_where(OauthConnection::user_id.eq(admin.id))
        .await?
        .expect("the token was made");
    assert!(scopes::can_write(&connection));
    assert!(connection.expires_at.is_some());

    app.get("/settings/ai-assistants")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("settings/AiAssistants")
        .has_count("connections", 1);

    let someone_else = User::factory().admin().with_two_factor().create().await?;
    app.delete(format!("/settings/ai-assistants/{}", connection.id))
        .acting_as(&someone_else)
        .await
        .assert_not_found();
    app.delete(format!("/settings/ai-assistants/{}", connection.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(OauthConnection::find(connection.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn mcp_6_apps_sign_in_with_oauth_and_pkce(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let client_id = register(&app).await;

    let query: String = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(authorization(&client_id).as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned())))
        .finish();
    app.get(format!("/oauth/authorize?{query}"))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .component("oauth/Authorize")
        .equals("app", "Assistant")
        .equals("returnsTo", "assistant.example")
        .equals("consent.scopes.1.key", "mcp:write")
        .equals("consent.scopes.1.optional", true);

    let code = approve(&app, &admin, &client_id, false).await;
    let tokens = exchange(&app, &client_id, &code, VERIFIER).await.assert_ok().json();
    assert_eq!(tokens["scope"], "mcp:read");
    let access = tokens["access_token"].as_str().unwrap();
    rpc(&app, access, "ping", json!({})).await;

    // A code works once.
    exchange(&app, &client_id, &code, VERIFIER)
        .await
        .assert_status(400)
        .assert_json_path("error", "invalid_grant");

    // A refresh token works once too; seeing it again ends the connection.
    let refresh = tokens["refresh_token"].as_str().unwrap();
    let refreshed = app
        .post("/api/oauth/token")
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", &client_id)])
        .await
        .assert_ok()
        .json();
    rpc(&app, refreshed["access_token"].as_str().unwrap(), "ping", json!({})).await;
    app.post("/api/oauth/token")
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", &client_id)])
        .await
        .assert_status(400);
    app.post("/api/mcp")
        .header("authorization", format!("Bearer {}", refreshed["access_token"].as_str().unwrap()))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn mcp_7_a_code_needs_its_verifier_and_its_app(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let client_id = register(&app).await;
    let other = register(&app).await;

    let code = approve(&app, &admin, &client_id, true).await;
    exchange(&app, &other, &code, VERIFIER).await.assert_status(400);

    let code = approve(&app, &admin, &client_id, true).await;
    exchange(&app, &client_id, &code, &"b".repeat(50)).await.assert_status(400);

    let code = approve(&app, &admin, &client_id, true).await;
    exchange(&app, &client_id, &code, VERIFIER)
        .await
        .assert_ok()
        .assert_json_path("scope", "mcp:read mcp:write");

    Ok(())
}

#[laravel::test]
async fn mcp_8_sign_ins_only_return_to_registered_addresses(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    for uri in ["javascript:alert(1)", "http://evil.example/callback", "https://ok.example/#fragment"] {
        app.post("/api/oauth/register")
            .json(json!({ "redirect_uris": [uri] }))
            .await
            .assert_status(400);
    }

    let client_id = register(&app).await;
    let mut decision = authorization(&client_id);
    decision["redirect_uri"] = json!("https://evil.example/steal");
    decision["approve"] = json!(true);
    app.post("/oauth/authorize")
        .acting_as(&admin)
        .with_session(sudo())
        .json(decision)
        .await
        .assert_status(400);

    let query = format!("client_id={client_id}&redirect_uri=https%3A%2F%2Fevil.example%2Fsteal&response_type=code");
    app.get(format!("/oauth/authorize?{query}"))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .component("oauth/Authorize")
        .satisfies::<String>("problem", |problem| !problem.is_empty());

    Ok(())
}

/// An app staff registered for the API connects here only if they let it ask for `mcp:read`, and
/// makes changes only with `mcp:write`.
#[laravel::test]
async fn mcp_apps_staff_registered_get_only_what_staff_allowed(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    for (client_id, scopes) in [("api-only", "pages:read"), ("reader", "mcp:read")] {
        create!(OauthClient {
            client_id,
            name: "Registered",
            redirect_uris: json!([REDIRECT]).to_string(),
            site_id: Some(1),
            scopes: Some(scopes.to_owned()),
        })
        .await?;
    }

    let mut decision = authorization("api-only");
    decision["approve"] = json!(true);
    app.post("/oauth/authorize")
        .acting_as(&admin)
        .with_session(sudo())
        .json(decision)
        .await
        .assert_redirect_contains(&format!("{REDIRECT}?error=access_denied"));
    assert_eq!(OauthConnection::query().count().await?, 0);

    // Asked for changes too, the reader is offered only reading, and its connection can't write.
    let code = approve(&app, &admin, "reader", true).await;
    exchange(&app, "reader", &code, VERIFIER).await.assert_ok();
    let connection = OauthConnection::query().first().await?.unwrap();
    assert!(!scopes::can_write(&connection));

    Ok(())
}

#[laravel::test]
async fn mcp_9_declining_and_customers_get_access_denied(app: Application) -> laravel::Result<()> {
    let client_id = register(&app).await;

    let mut decision = authorization(&client_id);
    decision["approve"] = json!(false);
    app.post("/oauth/authorize")
        .acting_as(&admin().await?)
        .with_session(sudo())
        .json(decision.clone())
        .await
        .assert_redirect_contains("error=access_denied");

    decision["approve"] = json!(true);
    app.post("/oauth/authorize")
        .acting_as(&User::factory().create().await?)
        .with_session(sudo())
        .json(decision)
        .await
        .assert_redirect_contains("error=access_denied");
    assert_eq!(OauthClient::query().count().await?, 1);

    Ok(())
}

#[cfg(module = "accounts")]
#[laravel::test]
async fn mcp_10_a_new_password_disconnects_every_assistant(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await?;
    let token = token(&user, true).await?;

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", PASSWORD),
            ("password", "Another-Horse-43"),
            ("password_confirmation", "Another-Horse-43"),
        ])
        .await
        .assert_redirect();

    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn mcp_11_expired_tokens_are_refused(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let token = token(&admin, true).await?;
    let mut connection = OauthConnection::first_where(OauthConnection::user_id.eq(admin.id)).await?.unwrap();
    laravel::model::update!(connection { expires_at: laravel::now().minus(1.minutes()) }).await?;

    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn mcp_12_notifications_get_no_answer_and_streams_arent_offered(app: Application) -> laravel::Result<()> {
    let token = token(&admin().await?, false).await?;

    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await
        .assert_status(202);
    app.get("/api/mcp").await.assert_status(405);

    Ok(())
}

#[laravel::test(app = mcp_off)]
async fn mcp_13_the_module_can_be_switched_off(app: Application) {
    app.post("/api/mcp").json(json!({})).await.assert_not_found();
    app.get("/.well-known/oauth-protected-resource/api/mcp").await.assert_not_found();
    app.get("/settings/ai-assistants").await.assert_not_found();
    // Sign-in stays for the API's apps, without the assistants' scopes.
    let discovery = app.get("/.well-known/oauth-authorization-server").await;
    if discovery.status().is_success() {
        let scopes = discovery.json()["scopes_supported"].to_string();
        assert!(!scopes.contains("mcp:"), "{scopes}");
    }
}

fn mcp_off() -> Application {
    with_module("mcp", false).create()
}

#[cfg(module = "pages")]
#[laravel::test]
async fn mcp_14_titles_without_latin_letters_still_get_a_slug(app: Application) -> laravel::Result<()> {
    let token = token(&admin().await?, true).await?;

    for title in ["会社概要", "Café au lait"] {
        let created = rpc(
            &app,
            &token,
            "tools/call",
            json!({ "name": "content_create", "arguments": { "type": "page", "title": title, "body": "Hi" } }),
        )
        .await;
        assert_eq!(created["result"]["isError"], false, "{created}");
    }
    let page = Page::first_where(Page::title.eq("会社概要")).await?.unwrap();
    assert!(page.slug.starts_with("page-"), "{}", page.slug);
    let page = Page::first_where(Page::title.eq("Café au lait")).await?.unwrap();
    assert_eq!(page.slug, "cafe-au-lait");

    Ok(())
}

#[laravel::test]
async fn mcp_15_tokens_only_work_on_the_site_they_were_made_for(app: Application) -> laravel::Result<()> {
    create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    let token = token(&admin().await?, false).await?;

    app.post("/api/mcp")
        .header("host", "shop.test")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await
        .assert_unauthorized();
    rpc(&app, &token, "ping", json!({})).await;

    Ok(())
}

#[laravel::test]
async fn mcp_16_each_connection_has_its_own_rate_limit(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let busy = token(&admin, false).await?;
    let other = token(&admin, false).await?;
    // A stopped clock keeps all 121 requests in one window.
    app.freeze_time();

    for _ in 0..120 {
        rpc(&app, &busy, "ping", json!({})).await;
    }
    app.post("/api/mcp")
        .header("authorization", format!("Bearer {busy}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after");
    rpc(&app, &other, "ping", json!({})).await;

    Ok(())
}

#[laravel::test]
async fn mcp_17_pruning_clears_expired_tokens_and_unused_apps(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let live = token(&admin, false).await?;
    let connection = OauthConnection::first_where(OauthConnection::user_id.eq(admin.id)).await?.unwrap();
    tokens::issue(&connection, Kind::Access, Some(laravel::now().minus(1.minutes()).timestamp())).await?;
    let unused = register(&app).await;
    let mut client = OauthClient::first_where(OauthClient::client_id.eq(unused.as_str())).await?.unwrap();
    laravel::model::update!(client { created_at: laravel::now().minus(2.days()).timestamp() }).await?;

    app.command("oauth:prune").await.assert_successful();

    assert_eq!(OauthToken::query().count().await?, 1);
    assert_eq!(OauthClient::query().count().await?, 0);
    rpc(&app, &live, "ping", json!({})).await;

    Ok(())
}

#[laravel::test]
async fn mcp_18_one_refresh_token_sent_twice_at_once_is_reuse(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let client_id = register(&app).await;
    let code = approve(&app, &admin, &client_id, false).await;
    let tokens = exchange(&app, &client_id, &code, VERIFIER).await.assert_ok().json();
    let refresh = tokens["refresh_token"].as_str().unwrap();
    let form = [("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", &client_id)];

    let (first, second) = tokio::join!(
        app.post("/api/oauth/token").form(form).into_future(),
        app.post("/api/oauth/token").form(form).into_future(),
    );
    let answers = [first.json(), second.json()];

    assert_eq!(answers.iter().filter(|answer| answer["access_token"].is_string()).count(), 1);
    assert_eq!(answers.iter().filter(|answer| answer["error"] == "invalid_grant").count(), 1);
    assert_eq!(OauthConnection::query().count().await?, 0, "the reuse ends the connection");

    Ok(())
}

/// Every module in this repository either offers the assistant tools or is listed, with its
/// reason, under "Modules without tools" in docs/ai-assistants.md. Modules fetched from elsewhere
/// (with a `.source.json`) decide for themselves.
#[laravel::test]
async fn mcp_19_every_module_offers_tools_or_says_why_not(_app: Application) {

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let doc = std::fs::read_to_string(root.join("docs/ai-assistants.md")).unwrap();
    let section = &doc[doc.find("### Modules without tools").unwrap()..];
    let without: Vec<&str> = section
        .lines()
        .filter_map(|line| line.strip_prefix("| `")?.split('`').next())
        .collect();

    for module in app::modules::installed() {
        let name = module.name();
        if root.join("modules").join(name).join(".source.json").exists() {
            continue;
        }
        let has_tools = !module.tools().is_empty();
        let listed = without.contains(&name);
        assert!(
            has_tools != listed,
            "the {name} module should either offer tools or be listed under \"Modules without tools\" \
             in docs/ai-assistants.md, not both or neither"
        );
    }

    let names: Vec<&str> = app::tools::all(&laravel::config()).iter().map(|tool| tool.name).collect();
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "tool names are unique");
}

/// Approving an app gives out a token that outlives the session, so it needs the password again.
#[laravel::test]
async fn mcp_20_approving_an_app_asks_for_the_password(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.get("/oauth/authorize?client_id=x")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/confirm-password");
    app.post("/oauth/authorize")
        .acting_as(&admin)
        .json(json!({ "approve": true }))
        .await
        .assert_status(423);

    Ok(())
}