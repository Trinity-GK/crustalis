//! Signing in with Google, GitHub or Microsoft.

use app::models::{Passkey, User};
use app::modules::social_login::SocialAccount;
use laravel::auth::social::{self, Provider};
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn with_google() -> Application {
    app::testing::configure()
        .with_env("SOCIAL_PROVIDERS", "google")
        .create()
}

fn with_google_and_no_registration() -> Application {
    app::testing::configure()
        .with_env("SOCIAL_PROVIDERS", "google")
        .with_env("REGISTRATION_ENABLED", "false")
        .create()
}

#[laravel::test]
async fn social_1_only_configured_providers_are_offered(app: Application) {
    let _social = social::fake();

    app.get("/auth/google/redirect").await.assert_not_found();
    app.get("/login")
        .await
        .assert_inertia()
        .missing("modules.social_login");
}

#[laravel::test(app = with_google)]
async fn social_1_new_people_sign_up_with_a_verified_address(app: Application) -> laravel::Result<()> {
    let social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-1")
            .name("Ada Lovelace")
            .verified_email("Ada@Example.com"),
    );

    app.get("/login")
        .await
        .assert_inertia()
        .equals("modules.social_login.providers", json!(["google"]));
    app.get("/auth/google/redirect").await.assert_redirect();
    social.assert_redirected(Provider::GOOGLE);
    app.get("/auth/github/redirect").await.assert_not_found();

    let response = app.get("/auth/google/callback").await;
    response.assert_redirect_to("/dashboard");
    app.get("/dashboard").with_cookies_from(&response).await.assert_ok();

    let user = User::first_where(User::email.eq("ada@example.com")).await?.unwrap();
    assert!(user.email_verified_at.is_some());
    assert!(
        SocialAccount::first_where(SocialAccount::provider_id.eq("google-1"))
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test(app = with_google)]
async fn social_2_returning_people_are_found_by_their_provider_id(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(SocialAccount {
        user_id: user.id,
        provider: Provider::GOOGLE,
        provider_id: "google-2"
    })
    .await?;

    // Their address at Google changed since; it doesn't matter.
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-2").verified_email("someone-else@example.com"),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);
    assert!(
        User::first_where(User::email.eq("someone-else@example.com"))
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test(app = with_google)]
async fn social_3_an_unconfirmed_account_loses_its_password_when_linked(app: Application) -> laravel::Result<()> {
    // Someone registered the owner's address with their own password, and never confirmed it.
    let squatted = create!(User::factory().unverified() { email: "owner@example.com", password: PASSWORD }).await?;
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-3").verified_email("owner@example.com"),
    );

    // ...and set up other ways in: a passkey and their own GitHub account.
    create!(Passkey {
        user_id: squatted.id,
        name: "Squatter's laptop",
        credential_id: laravel::str::random(32),
        user_handle: "00".repeat(64),
        static_state: "00",
        dynamic_state: "00000000000000",
    })
    .await?;
    create!(SocialAccount {
        user_id: squatted.id,
        provider: Provider::GITHUB,
        provider_id: "squatter"
    })
    .await?;

    app.get("/auth/google/callback").await.assert_redirect_to("/dashboard");

    app.post("/login")
        .form([("email", "owner@example.com"), ("password", PASSWORD)])
        .await
        .assert_invalid(&["email"]);
    assert!(squatted.fresh().await?.unwrap().email_verified_at.is_some());
    assert_eq!(
        Passkey::query()
            .filter(Passkey::user_id.eq(squatted.id))
            .count()
            .await?,
        0
    );
    let linked = SocialAccount::query()
        .filter(SocialAccount::user_id.eq(squatted.id))
        .get()
        .await?;
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].provider_id, "google-3");

    Ok(())
}

#[laravel::test(app = with_google)]
async fn social_3_unconfirmed_addresses_never_link_or_sign_up(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-4").unverified_email(&user.email),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/login")
        .assert_guest();
    assert_eq!(SocialAccount::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = with_google)]
async fn social_4_two_factor_still_applies(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_two_factor().create().await?;
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-5").verified_email(&user.email),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/two-factor-challenge")
        .assert_guest();

    Ok(())
}

#[laravel::test(app = with_google_and_no_registration)]
async fn social_4_no_new_accounts_while_registration_is_off(app: Application) -> laravel::Result<()> {
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-6").verified_email("new@example.com"),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/login")
        .assert_guest();
    assert!(User::first_where(User::email.eq("new@example.com")).await?.is_none());

    Ok(())
}

#[laravel::test(app = with_google)]
async fn social_4_people_who_cancel_go_back_to_log_in(app: Application) {
    let _social = social::fake().denied(Provider::GOOGLE);

    app.get("/auth/google/callback").await.assert_redirect_to("/login");
}

/// GDPR-1: linked accounts are in the person's data export, without the provider's ID for them.
#[laravel::test]
async fn social_5_linked_accounts_are_in_the_data_export(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(SocialAccount {
        user_id: user.id,
        provider: Provider::GITHUB,
        provider_id: "github-secret-id",
    })
    .await?;

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(app::testing::sudo())
        .await;
    response.assert_ok();

    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    assert_eq!(data["modules"]["social_login"]["linked_accounts"][0]["provider"], "github");
    assert!(!response.text().contains("github-secret-id"));

    Ok(())
}
