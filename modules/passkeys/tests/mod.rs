//! Passkeys: adding and removing them in settings, and the sign-in ceremony's guard rails. The
//! full ceremony with a real (virtual) authenticator runs in the browser tests.

use app::models::User;
use app::modules::passkeys::Passkey;
use app::testing::sudo;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

/// Browsers only accept passkeys for a domain name, so these tests run as `localhost`.
fn app_on_localhost() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "http://localhost")
        .create()
}

fn app_on_ip_address() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "http://127.0.0.1:8000")
        .create()
}

async fn passkey_for(user: &User, name: &str) -> laravel::Result<Passkey> {
    create!(Passkey {
        user_id: user.id,
        name,
        credential_id: laravel::str::random(32),
        user_handle: "00".repeat(64),
        static_state: "00",
        dynamic_state: "00000000000000",
    })
    .await
}

#[laravel::test]
async fn passkey_1_settings_need_a_fresh_password_and_list_only_your_own(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    passkey_for(&user, "Laptop").await?;
    passkey_for(&other, "Someone else's phone").await?;

    app.get("/settings/passkeys")
        .acting_as(&user)
        .await
        .assert_redirect_to("/confirm-password");

    app.get("/settings/passkeys")
        .acting_as(&user)
        .with_session(sudo())
        .await
        .assert_inertia()
        .component("settings/Passkeys")
        .has_count("passkeys", 1)
        .equals("passkeys.0.name", "Laptop")
        .missing("passkeys.0.credential_id")
        .missing("passkeys.0.static_state");

    Ok(())
}

#[laravel::test(app = app_on_localhost)]
async fn passkey_2_registration_options_name_this_site_and_the_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/passkeys/options")
        .acting_as(&user)
        .with_session(sudo())
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("rp.id", "localhost")
        .assert_json_path("user.name", user.email.as_str())
        .assert_json_path("authenticatorSelection.userVerification", "required")
        .assert_json_path_where("challenge", |challenge: String| challenge.len() >= 16);

    Ok(())
}

#[laravel::test]
async fn passkey_3_a_forged_or_unrequested_registration_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let forged = json!({ "id": "abc", "rawId": "abc", "type": "public-key", "response": {} }).to_string();

    // Without asking for options first, there's no ceremony to finish.
    app.post("/settings/passkeys")
        .acting_as(&user)
        .with_session(sudo())
        .form([("name", "Phone"), ("credential", forged.as_str())])
        .await
        .assert_invalid(&["credential"]);

    assert_eq!(Passkey::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn passkey_4_you_can_rename_and_remove_only_your_own(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let mine = passkey_for(&user, "Laptop").await?;
    let theirs = passkey_for(&other, "Phone").await?;

    app.put(format!("/settings/passkeys/{}", mine.id))
        .acting_as(&user)
        .with_session(sudo())
        .form([("name", "Work laptop")])
        .await
        .assert_redirect();
    assert_eq!(mine.fresh().await?.unwrap().name, "Work laptop");

    app.delete(format!("/settings/passkeys/{}", theirs.id))
        .acting_as(&user)
        .with_session(sudo())
        .await
        .assert_not_found();

    app.delete(format!("/settings/passkeys/{}", mine.id))
        .acting_as(&user)
        .with_session(sudo())
        .await
        .assert_redirect();

    assert_eq!(Passkey::query().count().await?, 1);

    Ok(())
}

#[laravel::test(app = app_on_localhost)]
async fn passkey_5_sign_in_refuses_answers_it_did_not_ask_for(app: Application) -> laravel::Result<()> {
    app.post("/login/passkey/options")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("rpId", "localhost")
        .assert_json_path("userVerification", "required");

    let forged = json!({ "id": "abc", "rawId": "abc", "type": "public-key", "response": {} }).to_string();
    app.post("/login/passkey")
        .form([("credential", forged.as_str())])
        .await
        .assert_invalid(&["credential"])
        .assert_guest();

    Ok(())
}

#[laravel::test(app = app_on_ip_address)]
async fn passkey_6_an_ip_address_app_url_offers_no_passkeys(app: Application) -> laravel::Result<()> {
    app.post("/login/passkey/options")
        .json(json!({}))
        .await
        .assert_not_found();
    app.get("/login").await.assert_inertia().missing("modules.passkeys");

    Ok(())
}

#[laravel::test]
async fn passkey_7_signing_in_with_one_counts_as_two_factor_for_staff(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let signed_in_with_passkey = |user_id: u64| json!({ "auth": { "passkey_user": user_id } });

    // Without an authenticator app or a passkey, staff are sent to set one up...
    app.get("/admin")
        .acting_as(&editor)
        .with_session(signed_in_with_passkey(editor.id))
        .await
        .assert_redirect_to("/settings/two-factor");

    passkey_for(&editor, "Laptop").await?;
    // ...a passkey lets them in when it's how they signed in...
    app.get("/admin")
        .acting_as(&editor)
        .with_session(signed_in_with_passkey(editor.id))
        .await
        .assert_ok();
    // ...but signing in with only the password still owes the second factor.
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_redirect_to("/settings/two-factor");

    Ok(())
}

/// The password alone mustn't add a second factor for staff whose second factor is a passkey:
/// they sign in with the passkey first.
#[laravel::test(app = app_on_localhost)]
async fn passkey_8_the_password_alone_adds_no_second_factor(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    passkey_for(&editor, "Laptop").await?;
    let with_password_only = sudo();
    let with_passkey = json!({ "auth": { "passkey_user": editor.id, "password_confirmed_at": laravel::now().timestamp().as_second() } });

    app.post("/settings/two-factor")
        .acting_as(&editor)
        .with_session(with_password_only.clone())
        .form([("current_password", "password")])
        .await
        .assert_invalid(&["current_password"]);
    assert!(editor.fresh().await?.unwrap().two_factor_secret.is_none());
    app.post("/settings/passkeys/options")
        .acting_as(&editor)
        .with_session(with_password_only.clone())
        .await
        .assert_forbidden();
    if app::modules::is_installed("mcp") {
        app.post("/settings/ai-assistants")
            .acting_as(&editor)
            .with_session(with_password_only.clone())
            .json(json!({ "name": "Mine", "expires_in_days": 30 }))
            .await
            .assert_forbidden();
    }
    // Nor an API token, which would outlive the session and skip the passkey for good.
    if app::modules::is_installed("api") {
        app.post("/settings/api-tokens")
            .acting_as(&editor)
            .with_session(with_password_only.clone())
            .json(json!({ "name": "Mine", "abilities": ["pages:read"] }))
            .await
            .assert_forbidden();
        assert_eq!(laravel::db::table("personal_access_tokens").count().await?, 0);
    }

    app.post("/settings/two-factor")
        .acting_as(&editor)
        .with_session(with_passkey)
        .form([("current_password", "password")])
        .await
        .assert_redirect();
    assert!(editor.fresh().await?.unwrap().two_factor_secret.is_some());

    Ok(())
}

#[laravel::test(app = app_on_localhost)]
async fn passkey_9_the_login_pages_offer_them_on_a_domain_name(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_inertia()
        .equals("modules.passkeys", json!({ "enabled": true }));

    Ok(())
}

/// Whoever made an account with someone else's address loses their passkey when the owner takes
/// the account back (`User::reclaim`), and the data export lists the owner's own.
#[laravel::test]
async fn passkey_10_reclaiming_an_account_removes_them_and_the_export_lists_them(_app: Application) -> laravel::Result<()> {
    let mut squatted = User::factory().unverified().create().await?;
    passkey_for(&squatted, "Squatter's laptop").await?;

    squatted.reclaim().await?;
    assert_eq!(Passkey::query().filter(Passkey::user_id.eq(squatted.id)).count().await?, 0);

    let owner = User::factory().create().await?;
    passkey_for(&owner, "Phone").await?;
    let data = app::modules::personal_data(&owner).await?;
    assert_eq!(data["passkeys"][0]["name"], "Phone");

    Ok(())
}
