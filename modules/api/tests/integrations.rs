//! Integrations: server-to-server access through a service account that can't sign in, made,
//! rotated and removed by staff (API-25 to API-29).

use app::models::{AuditLog, SiteRole, User, UserPolicy};
use app::modules::api::models::{PersonalAccessToken, matches_ip};
use app::notices::{Audience, recipients};
use app::testing::sudo;
use cms_module_pages::models::Page;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::content::{admin, allow_writing, bearer, writer};

/// Makes an integration as `admin` and returns its token, flashed to be shown once.
async fn make(app: &Application, admin: &User, input: Value) -> String {
    let made = app
        .post("/admin/api/integrations")
        .acting_as(admin)
        .with_session(sudo())
        .json(input)
        .await;
    made.assert_redirect();
    flashed(&made)
}

fn flashed(response: &laravel::testing::TestResponse) -> String {
    response
        .session("api_integration_token")
        .and_then(|token| token.as_str().map(str::to_owned))
        .expect("the new token is shown")
}

async fn integration(name: &str) -> laravel::Result<(PersonalAccessToken, User)> {
    let token = PersonalAccessToken::first_where(PersonalAccessToken::name.eq(name))
        .await?
        .expect("made");
    let account = User::find(token.user_id).await?.expect("its account");
    Ok((token, account))
}

/// API-25: staff with `api.manage` make an integration: a service account with a role on this
/// site and one token that must expire, with only scopes its role could hold. The token is shown
/// once and works on the API as the account.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_25_staff_make_integrations(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    writer().await?;
    let post = |input: Value| {
        app.post("/admin/api/integrations")
            .acting_as(&admin)
            .with_session(sudo())
            .json(input)
    };
    post(json!({ "name": "Sync", "role": "admin", "scopes": ["pages:read"], "expires_in_days": 30 }))
        .await
        .assert_invalid(&["role"]);
    post(json!({ "name": "Sync", "role": "writer", "scopes": ["pages:read"], "allowed_ips": ["not an address"], "expires_in_days": 30 }))
        .await
        .assert_invalid(&["allowed_ips"]);
    post(json!({ "name": "Sync", "role": "writer", "scopes": ["pages:read"] }))
        .await
        .assert_invalid(&["expires_in_days"]);
    // Writing is off on this site, so no write scope is offered to its role.
    post(json!({ "name": "Sync", "role": "writer", "scopes": ["pages:write"], "expires_in_days": 30 }))
        .await
        .assert_invalid(&["scopes"]);
    assert_eq!(User::query().filter(User::service_account.eq(true)).count().await?, 0);

    let token = make(
        &app,
        &admin,
        json!({ "name": "Sync", "role": "writer", "scopes": ["pages:read", "profile:read"], "allowed_ips": ["127.0.0.1", "127.0.0.1"], "expires_in_days": 30 }),
    )
    .await;
    assert!(token.starts_with("cms_"));

    let (record, account) = integration("Sync").await?;
    assert!(record.is_integration());
    assert_eq!(record.site_id, Some(1));
    assert_eq!(record.allowed(), vec!["127.0.0.1"]);
    assert!(record.expires_at.is_some());
    assert!(account.service_account);
    assert_eq!(account.name, "Sync");
    assert_eq!(account.role, "user");
    assert_eq!(account.role_here().await?, "writer");

    let me = app.get("/api/v1/me").header("authorization", bearer(&token)).await.assert_ok().json();
    assert_eq!(me["id"], account.id);
    app.get("/api/v1/content/page").header("authorization", bearer(&token)).await.assert_ok();

    // Integrations aren't among people's tokens, which staff revoke elsewhere on the screen.
    app.get("/admin/api")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("integrations.0.role", "writer")
        .equals("tokens", json!([]));
    app.delete(format!("/admin/api/tokens/{}", record.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_not_found();

    let entry = AuditLog::first_where(AuditLog::event.eq("api_integration.created")).await?.expect("audited");
    assert_eq!(entry.description, "Made the integration “Sync”");

    // An editor without api.manage can't make one.
    let editor = User::factory().editor().with_two_factor().create().await?;
    app.post("/admin/api/integrations")
        .acting_as(&editor)
        .with_session(sudo())
        .json(json!({ "name": "Mine", "role": "writer", "scopes": ["pages:read"], "expires_in_days": 30 }))
        .await
        .assert_forbidden();

    Ok(())
}

/// API-26: a service account never has a session: not with a password, not one carried over, not
/// by impersonation, and staff notices don't go to it.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_26_service_accounts_never_sign_in(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    make(
        &app,
        &admin,
        json!({ "name": "Import", "role": "editor", "scopes": ["pages:read"], "expires_in_days": 30 }),
    )
    .await;
    let (_, mut account) = integration("Import").await?;
    update!(account { password: "Correct-Horse-42" }).await?;

    app.post("/login")
        .form([("email", account.email.as_str()), ("password", "Correct-Horse-42")])
        .await
        .assert_invalid_messages(&[("email", "These credentials do not match our records.")]);
    app.get("/settings/profile")
        .acting_as(&account)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    assert!(!UserPolicy::impersonate(&admin, &account).await?.allowed());
    let staff = recipients(&Audience::Permission(app::models::Permission::AdminAccess), None).await?;
    assert!(staff.iter().all(|user| user.id != account.id));

    Ok(())
}

/// API-27: an integration's token works only from the addresses staff list, IPv4 seen as IPv6
/// included, and from anywhere when they list none.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_27_integrations_work_only_from_their_addresses(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let token = make(
        &app,
        &admin,
        json!({ "name": "Feed", "role": "editor", "scopes": ["pages:read"], "allowed_ips": ["203.0.113.0/24", "2001:db8::1"], "expires_in_days": 30 }),
    )
    .await;
    let from = |ip: &str| {
        app.get("/api/v1/content/page")
            .header("authorization", bearer(&token))
            .with_ip(ip.parse::<std::net::IpAddr>().unwrap())
    };
    from("203.0.113.9").await.assert_ok();
    from("2001:db8::1").await.assert_ok();
    from("198.51.100.1").await.assert_unauthorized();
    from("127.0.0.1").await.assert_unauthorized();

    assert!(matches_ip("203.0.113.0/24", "::ffff:203.0.113.7".parse().unwrap()));
    assert!(!matches_ip("203.0.113.7", "203.0.113.8".parse().unwrap()));

    let (record, _) = integration("Feed").await?;
    app.put(format!("/admin/api/integrations/{}", record.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "name": "Feed", "role": "editor", "scopes": ["pages:read"], "allowed_ips": [] }))
        .await
        .assert_redirect();
    from("198.51.100.1").await.assert_ok();

    Ok(())
}

/// API-28: what an integration may do follows its role, as for people: with writing allowed and
/// its role among those that write, it writes pages, audited as its account through the API.
/// Changing its role takes away what the new role lacks.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_28_integrations_write_as_their_role(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    writer().await?;
    allow_writing(&["pages"], &["writer"]).await?;
    let token = make(
        &app,
        &admin,
        json!({ "name": "Importer", "role": "writer", "scopes": ["pages:read", "pages:write"], "expires_in_days": 30 }),
    )
    .await;
    let (record, account) = integration("Importer").await?;

    app.post("/api/v1/content/page")
        .header("authorization", bearer(&token))
        .json(json!({ "title": "Imported", "body": "Hi" }))
        .await
        .assert_created();
    assert_eq!(Page::query().filter(Page::title.eq("Imported")).count().await?, 1);
    let entry = AuditLog::query()
        .filter(AuditLog::actor_id.eq(Some(account.id)))
        .order_by(AuditLog::id.desc())
        .first()
        .await?
        .expect("the write is audited as the integration");
    assert_eq!(entry.properties.unwrap()["via"], "API (Importer)");

    // Writing tokens last no longer than the site allows, so this one can't gain a year.
    app.post(format!("/admin/api/integrations/{}/token", record.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "expires_in_days": 365 }))
        .await
        .assert_invalid(&["expires_in_days"]);

    // As a plain user it may no longer write.
    app.put(format!("/admin/api/integrations/{}", record.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "name": "Importer", "role": "user", "scopes": ["pages:read", "pages:write"] }))
        .await
        .assert_invalid(&["scopes"]);
    let only_its_site = SiteRole::query()
        .filter(SiteRole::user_id.eq(account.id))
        .count()
        .await?;
    assert_eq!(only_its_site, 1);

    Ok(())
}

/// API-29: rotating makes a new token and stops the old one at once; removing stops the token
/// and suspends the account, which the audit log keeps.
#[cfg(module = "admin")]
#[laravel::test]
async fn api_29_staff_rotate_or_remove_integrations(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let old = make(
        &app,
        &admin,
        json!({ "name": "Backup", "role": "editor", "scopes": ["pages:read"], "expires_in_days": 30 }),
    )
    .await;
    let (record, account) = integration("Backup").await?;

    let rotated = app
        .post(format!("/admin/api/integrations/{}/token", record.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "expires_in_days": 7 }))
        .await;
    rotated.assert_redirect();
    let new = flashed(&rotated);
    assert_ne!(old, new);
    app.get("/api/v1/content/page").header("authorization", bearer(&old)).await.assert_unauthorized();
    app.get("/api/v1/content/page").header("authorization", bearer(&new)).await.assert_ok();
    app.travel(8.days());
    app.get("/api/v1/content/page").header("authorization", bearer(&new)).await.assert_unauthorized();

    app.delete(format!("/admin/api/integrations/{}", record.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();
    assert!(PersonalAccessToken::find(record.id).await?.is_none());
    assert!(User::find(account.id).await?.expect("kept").is_suspended());

    for event in ["api_integration.rotated", "api_integration.removed"] {
        assert!(AuditLog::first_where(AuditLog::event.eq(event)).await?.is_some(), "{event}");
    }

    // A person's token isn't an integration's.
    let person = User::factory().create().await?;
    let theirs = laravel::model::create!(PersonalAccessToken {
        user_id: person.id,
        site_id: Some(1),
        name: "CLI",
        token_hash: "1".repeat(64),
        prefix: "cms_1111",
        abilities: r#"["profile:read"]"#,
    })
    .await?;
    app.delete(format!("/admin/api/integrations/{}", theirs.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn api_integration_audit_entries_have_a_japanese_pattern(_app: Application) {
    for description in [
        "Made the integration “Sync”",
        "Changed the integration “Sync”",
        "Removed the integration “Sync”",
        "Made a new token for the integration “Sync”",
    ] {
        assert_ne!(app::support::i18n::translate("ja", description), description);
    }
}
