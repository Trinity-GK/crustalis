//! Audit entries are stored in English and translated when shown. Every description the app writes
//! (see `Entry::new` calls) must have a Japanese pattern in resources/lang/ja/server.json.

use app::support::i18n;
use laravel::testing::prelude::*;

/// One example of every description the app records, filled in the way the code fills it.
const DESCRIPTIONS: &[&str] = &[
    "Added “Home” to the main menu",
    "Cached 3 route(s) for visitors",
    "Turned the response cache off",
    "Emptied the response cache",
    "Changed “Home” in the main menu",
    "Removed “Home” from the main menu",
    "Reordered the main menu",
    "Shared a preview of “About”",
    "Rescheduled “About”",
    "Revoked a preview of “About”",
    "Added “GitHub” to the footer menu",
    "Changed “GitHub” in the footer menu",
    "Removed “GitHub” from the footer menu",
    "Reordered the footer menu",
    "Created API token “CLI”",
    "Revoked API token “CLI”",
    "Connected the AI assistant “Assistant”",
    "Created the AI assistant token “Desk Assistant”",
    "Disconnected the AI assistant “Assistant”",
    "Disconnected “Assistant”: a refresh token was used twice",
    "Turned off two-factor authentication",
    "Turned on two-factor authentication",
    "Entered a wrong two-factor code",
    "Reset another user's two-factor authentication",
    "Failed sign-in attempt",
    "Too many sign-in attempts",
    "Signed in with a password",
    "Signed in with 2FA",
    "Signed in with an email link",
    "Signed in with a linked account",
    "Signed in with a passkey",
    "Linked their GitHub account",
    "Added passkey “Laptop”",
    "Added webhook “Search”",
    "Changed webhook “Search”",
    "Removed webhook “Search”",
    "Added script “Analytics”",
    "Changed script “Analytics”",
    "Removed script “Analytics”",
    "Added site “Shop”",
    "Changed site “Shop”",
    "Removed passkey “Laptop”",
    "Deleted their own account",
    "Signed out",
    "Signed out of all other devices",
    "Confirmed their password for a sensitive action",
    "Reset their password with an email link",
    "Requested a password reset link",
    "Changed their password",
    "Signed in with a recovery code",
    "Generated new recovery codes",
    "Created an account",
    "Signed out another device",
    "Opened the site as casey@example.test",
    "Started viewing the site as casey@example.test",
    "Stopped viewing the site as casey@example.test",
    "Approved changes to “About us”",
    "Sent changes to “About us” for approval",
    "Sent the ja translation of “About us” for approval",
    "Withdrew changes to “About us”",
    "Rejected changes to “About us”",
    "Created page “About us”",
    "Copied page “About us”",
    "Updated the “Examples” settings",
    "Saved page “About us”",
    "Permanently deleted page “About us”",
    "Restored page “About us” from the trash",
    "Restored an earlier version of “About us”",
    "Saved the ja translation of “About us”",
    "Removed the ja translation of “About us”",
    "Moved page “About us” to the trash",
    "Created role Writer",
    "Deleted role Writer",
    "Updated role Writer",
    "Updated the site settings",
    "Changed the email provider",
    "Removed the email provider; email goes out as .env says",
    "Created backup backup-20261207-033000.dump",
    "Downloaded backup backup-20261207-033000.dump",
    "Discarded failed job 9b2e4c1a-0d3f-4e5a-8b6c-7d8e9f0a1b2c",
    "Retried failed job 9b2e4c1a-0d3f-4e5a-8b6c-7d8e9f0a1b2c",
    "Created user casey@example.test",
    "Deleted user casey@example.test",
    "Set a new password for casey@example.test",
    "Changed casey@example.test's role to editor",
    "Updated user casey@example.test",
    "Suspended casey@example.test",
    "Unsuspended casey@example.test",
];

#[laravel::test]
async fn i18n_8_every_audit_description_has_a_japanese_pattern(_app: Application) {
    let untranslated: Vec<&str> = DESCRIPTIONS
        .iter()
        .copied()
        .filter(|description| i18n::translate("ja", description) == *description)
        .collect();

    assert!(untranslated.is_empty(), "no Japanese pattern for: {untranslated:#?}");

    // Values are carried over, and the more specific pattern wins over "Deleted :name".
    assert_eq!(
        i18n::translate("ja", "Deleted role Writer"),
        "ロールWriterを削除しました"
    );
    assert_eq!(
        i18n::translate("ja", "Approved changes to “About us”"),
        "「About us」の変更を承認しました"
    );
}

#[laravel::test]
#[cfg_attr(not(all(module = "accounts", module = "admin")), allow(unused_variables))]
async fn i18n_9_every_permission_has_a_japanese_name(app: Application) -> laravel::Result<()> {
    let untranslated: Vec<&str> = app::models::Permission::all()
        .into_iter()
        .map(|permission| permission.label())
        .filter(|label| i18n::translate("ja", label) == *label)
        .collect();
    assert!(untranslated.is_empty(), "no Japanese name for: {untranslated:#?}");

    // The roles editor (the accounts module's, in the admin) shows them in the viewer's language.
    #[cfg(all(module = "accounts", module = "admin"))]
    {
        let admin = app::models::User::factory().admin().with_two_factor().create().await?;
        app.get("/admin/roles/create")
            .acting_as(&admin)
            .with_session(app::testing::sudo())
            .header("accept-language", "ja")
            .await
            .assert_inertia()
            .contains(
                "permissions",
                json!({ "key": "admin.access", "label": "管理画面を開く", "module": null }),
            );
    }

    Ok(())
}
