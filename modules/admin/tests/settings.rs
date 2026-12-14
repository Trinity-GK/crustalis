//! Admin → Settings and the forms that ask for the password again (sudo mode).

use app::models::{DEFAULT_SITE, User};
use app::testing::sudo;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

async fn admin() -> laravel::Result<User> {
    laravel::model::create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await
}

#[laravel::test]
async fn sudo_1_sensitive_actions_need_a_recent_password(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let url = format!("/admin/sites/{DEFAULT_SITE}");

    app.put(&url)
        .acting_as(&admin)
        .header("referer", "/admin/sites")
        .form([("name", "Renamed"), ("key", "default")])
        .await
        .assert_redirect_to("/confirm-password");

    app.put(&url)
        .acting_as(&admin)
        .header("accept", "application/json")
        .json(json!({ "name": "Renamed", "key": "default" }))
        .await
        .assert_status(423);

    app.assert_database_missing("sites", json!({ "name": "Renamed" })).await;

    Ok(())
}

#[laravel::test]
async fn sudo_2_confirming_lasts_three_hours(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.post("/confirm-password")
        .acting_as(&admin)
        .form([("password", "wrong")])
        .await
        .assert_invalid(&["password"]);

    let confirmed = app
        .post("/confirm-password")
        .acting_as(&admin)
        .form([("password", PASSWORD)])
        .await;
    confirmed.assert_redirect();
    assert!(confirmed.session("auth.password_confirmed_at").is_some());

    let session = sudo();

    app.travel(2.hours());
    app.get(format!("/admin/sites/{DEFAULT_SITE}/edit"))
        .acting_as(&admin)
        .with_session(session.clone())
        .await
        .assert_ok();

    app.travel(2.hours());
    app.get(format!("/admin/sites/{DEFAULT_SITE}/edit"))
        .acting_as(&admin)
        .with_session(session)
        .await
        .assert_redirect_to("/confirm-password");

    Ok(())
}

#[laravel::test]
async fn sudo_5_forms_ask_for_the_password_when_they_open(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    // Asked when the form opens, nothing typed is lost on the way to /confirm-password.
    for url in ["/admin/settings/email", "/admin/sites/create", "/admin/system"] {
        app.get(url)
            .acting_as(&admin)
            .await
            .assert_redirect_to("/confirm-password");
        app.get(url).acting_as(&admin).with_session(sudo()).await.assert_ok();
    }

    Ok(())
}

#[laravel::test]
async fn set_1_site_settings_change_the_site(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.put("/admin/settings")
        .acting_as(&admin)
        .form([
            ("site_name", "Acme News"),
            ("tagline", "Daily"),
            ("contact_email", "Hello@Acme.test"),
        ])
        .await
        .assert_redirect();

    app.get("/login").await.assert_inertia().equals("appName", "Acme News");

    Ok(())
}
