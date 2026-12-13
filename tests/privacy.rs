//! People can take their data with them and delete their account themselves (GDPR articles 15, 17
//! and 20).

use app::models::User;
use app::testing::sudo;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

#[laravel::test]
async fn gdpr_1_people_can_download_their_data(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com" }).await?;
    #[cfg(module = "pages")]
    create!(cms_module_pages::models::Page::factory() { author_id: user.id, title: "My page" }).await?;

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
    #[cfg(module = "pages")]
    assert_eq!(data["modules"]["pages"]["pages_written"][0]["title"], "My page");

    let text = response.text();
    for secret in ["password", "two_factor_secret", "token_hash", "remember_token"] {
        assert!(!text.contains(secret), "the export leaves out {secret}");
    }

    Ok(())
}

/// What staff did to someone's account is in their export, but not the staff member's address or
/// browser.
#[laravel::test]
async fn gdpr_3_the_export_leaves_out_other_peoples_addresses(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let staff = User::factory().admin().create().await?;
    create!(app::models::AuditLog {
        actor_id: Some(staff.id),
        event: "user.updated",
        description: "Changed the account",
        subject_type: Some("user"),
        subject_id: Some(user.id as i64),
        ip_address: Some("198.51.100.23"),
        user_agent: Some("Staff browser"),
    })
    .await?;

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(sudo())
        .await;
    let text = response.assert_ok().text();
    assert!(text.contains("Changed the account"));
    assert!(!text.contains("198.51.100.23") && !text.contains("Staff browser"));

    Ok(())
}

#[laravel::test]
async fn gdpr_2_people_can_delete_their_account(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com", password: PASSWORD }).await?;
    #[cfg(module = "pages")]
    let page = create!(cms_module_pages::models::Page::factory() { author_id: user.id }).await?;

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
    #[cfg(module = "pages")]
    assert_eq!(
        page.fresh().await?.unwrap().author_id,
        None,
        "pages stay, without an author"
    );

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
