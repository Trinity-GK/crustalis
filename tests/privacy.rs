//! People can take their data with them and delete their account themselves (GDPR articles 15, 17
//! and 20).

use app::models::{ContactMessage, Page, PersonalAccessToken, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn sudo() -> serde_json::Value {
    json!({ "auth": { "password_confirmed_at": laravel::now().timestamp().as_second() } })
}

#[laravel::test]
async fn gdpr_1_people_can_download_their_data(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com" }).await?;
    create!(Page::factory() { author_id: user.id, title: "My page" }).await?;
    create!(ContactMessage::factory() { email: "ada@example.com", message: "Hello there" }).await?;
    create!(PersonalAccessToken {
        user_id: user.id,
        name: "Laptop",
        token_hash: "x",
        prefix: "p",
        abilities: "pages:read"
    })
    .await?;

    // A fresh password confirmation first: the file holds personal data.
    app.get("/settings/account/export")
        .acting_as(&user)
        .await
        .assert_redirect_to("/confirm-password");

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(sudo())
        .await;
    response.assert_ok();

    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    assert_eq!(data["account"]["email"], "ada@example.com");
    assert_eq!(data["pages_written"][0]["title"], "My page");
    assert_eq!(data["contact_messages"][0]["message"], "Hello there");
    assert_eq!(data["api_tokens"][0]["name"], "Laptop");

    let text = response.text();
    for secret in ["password", "two_factor_secret", "token_hash", "remember_token"] {
        assert!(!text.contains(secret), "the export leaves out {secret}");
    }

    Ok(())
}

#[laravel::test]
async fn gdpr_2_people_can_delete_their_account(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com", password: PASSWORD }).await?;
    let page = create!(Page::factory() { author_id: user.id }).await?;
    create!(ContactMessage::factory() { email: "ada@example.com" }).await?;

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "wrong")])
        .await
        .assert_invalid(&["password"]);
    assert!(user.fresh().await?.is_some());

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", PASSWORD)])
        .await
        .assert_redirect_to("/")
        .assert_guest();

    assert!(User::find(user.id).await?.is_none());
    assert_eq!(
        page.fresh().await?.unwrap().author_id,
        None,
        "pages stay, without an author"
    );
    assert_eq!(ContactMessage::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn gdpr_2_the_only_admin_cannot_delete_themselves(app: Application) -> laravel::Result<()> {
    let admin = create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await?;

    app.delete("/settings/account")
        .acting_as(&admin)
        .form([("password", PASSWORD)])
        .await
        .assert_invalid(&["password"]);
    assert!(User::find(admin.id).await?.is_some());

    Ok(())
}
