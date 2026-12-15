//! Admin → System: failed jobs, backups and the update check.

use app::models::{User};
use app::testing::sudo;
use laravel::http::client;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

async fn admin() -> laravel::Result<User> {
    laravel::model::create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await
}

#[laravel::test]
async fn sys_1_only_system_managers_see_jobs_and_backups(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let admin = admin().await?;

    app.get("/admin/system")
        .acting_as(&editor)
        .with_session(sudo())
        .await
        .assert_forbidden();
    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_ok();

    app.get("/admin/system/backups/..%2F..%2F.env")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn sys_2_failed_jobs_say_what_they_were(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    laravel::db::table("failed_jobs")
        .insert(laravel::db::values! {
            job_id: "a1",
            connection: "database",
            queue: "default",
            payload: r#"{"version":1,"id":"a1","job":"app::jobs::SendNewsletter","data":{}}"#,
            error: "Connection refused\nat line 3",
            failed_at: laravel::now().timestamp(),
        })
        .await?;

    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("failed.0.name", "Send newsletter")
        .equals("failed.0.error", "Connection refused");

    Ok(())
}

#[laravel::test]
async fn sys_3_a_newer_release_shows_on_system_and_the_overview(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.github.com/*",
        json!({
            "tag_name": "v99.1.0",
            "name": "99.1.0: Later",
            "html_url": "https://github.com/Trinity-GK/crustalis/releases/tag/v99.1.0",
            "published_at": "2027-01-01T00:00:00Z",
        }),
    );
    let admin = admin().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("update", serde_json::Value::Null);

    app.post("/admin/system/update-checks")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.post("/admin/system/update-checks")
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("update.available", true)
        .equals("update.major", true)
        .equals("update.latest.version", "99.1.0")
        .equals("update.latest.name", "99.1.0: Later");
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("update.latest.version", "99.1.0");
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("update", serde_json::Value::Null);

    Ok(())
}

/// The releases since this site's version come with their notes and what they change here: the
/// modules this site has, their migrations and new settings, apart from modules it doesn't have.
#[laravel::test]
async fn sys_5_an_update_says_what_it_changes_for_this_site(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(
            "api.github.com/repos/Trinity-GK/crustalis/compare/*",
            json!({ "files": [
                { "filename": "modules/media/src/lib.rs", "status": "modified" },
                { "filename": "modules/media/database/migrations/2099_01_01_000001_image_credits.rs", "status": "added" },
                { "filename": "modules/guestbook/module.json", "status": "added" },
                { "filename": "modules/guestbook/src/lib.rs", "status": "added" },
                { "filename": "modules/fax/src/lib.rs", "status": "modified" },
                { "filename": "docs/upgrading.md", "status": "modified" },
                { "filename": ".env.example", "status": "modified", "patch": "@@ -1 +1,2 @@\n+IMAGE_CREDITS_STYLE=line" },
            ] }),
        )
        .with(
            "api.github.com/*",
            json!([
                {
                    "tag_name": "v99.1.0",
                    "name": "99.1.0: Credits",
                    "html_url": "https://github.com/Trinity-GK/crustalis/releases/tag/v99.1.0",
                    "body": "Images can credit their makers.\n\n- Image credits under each picture ([Media](docs/modules/media.md)).\n  - **Upgrade notes:** set `IMAGE_CREDITS_STYLE`.\n- **Fixed:** the fax module sent blank pages.",
                },
                { "tag_name": "v99.2.0-rc.1", "prerelease": true, "body": "- Not yet." },
                { "tag_name": "v99.0.0", "name": "99.0.0", "body": "- **Security:** sign-in is stricter." },
                { "tag_name": "v1.0.0", "name": "1.0.0", "body": "- Long ago." },
            ]),
        );
    let admin = admin().await?;

    app.post("/admin/system/update-checks")
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("update.latest.version", "99.1.0")
        .has_count("update.releases", 2)
        .equals("update.releases.0.summary", "Images can credit their makers.")
        .equals("update.releases.0.docsUrl", "https://github.com/Trinity-GK/crustalis/blob/v99.1.0/")
        .equals("update.releases.0.notes.0.modules", json!(["media"]))
        .equals("update.releases.0.notes.0.here", true)
        .equals("update.releases.0.notes.0.upgrade", "set `IMAGE_CREDITS_STYLE`.")
        .equals("update.releases.0.notes.1.kind", "fixed")
        .equals("update.releases.0.notes.1.modules", json!(["fax"]))
        .equals("update.releases.0.notes.1.here", false)
        .equals("update.releases.1.notes.0.kind", "security")
        .equals("update.impact.modules", json!([{ "name": "media", "files": 2, "migrations": ["image_credits"] }]))
        .equals("update.impact.newModules", json!(["guestbook"]))
        .equals("update.impact.elsewhere", json!(["fax"]))
        .equals(
            "update.impact.settings",
            json!([{ "name": "IMAGE_CREDITS_STYLE", "optional": false, "set": false }]),
        )
        .equals("update.impact.upgradeNotes", 1)
        .equals("update.impact.compared", true);

    Ok(())
}

#[laravel::test]
async fn sys_4_a_failed_update_check_says_why(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("api.github.com/*", client::failed_connection());
    let admin = admin().await?;

    app.post("/admin/system/update-checks")
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("update.available", false)
        .equals("update.error", "The release list didn't answer.");

    Ok(())
}
