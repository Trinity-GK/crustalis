//! Admin → Settings → Email: a provider chosen in the admin carries every email, in place of `.env`.

use app::mail::TestEmail;
use app::models::{AuditLog, MailSetting, User};
use app::testing::sudo;
use laravel::http::client;
use laravel::mail::{Mailable, Message};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

struct Hello;

impl Mailable for Hello {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new().subject("Hello").text("Hi there").html("<p>Hi there</p>"))
    }
}

#[laravel::test]
async fn mail_1_only_settings_admins_open_the_page(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    app.get("/admin/settings/email")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    app.get("/admin/settings/email")
        .acting_as(&admin().await?)
        .await
        .assert_inertia()
        .component("admin/EmailSettings")
        .equals("setting", json!(null))
        .equals("envMailer", "log");

    Ok(())
}

#[laravel::test]
async fn mail_2_the_key_is_stored_encrypted_and_never_shown(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.put("/admin/settings/email")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "provider": "postmark", "secret": "pm-secret-token", "from_address": "News@Example.com" }))
        .await
        .assert_redirect();

    let setting = MailSetting::query().first().await?.expect("saved");
    assert_eq!(setting.provider, "postmark");
    assert_eq!(setting.from_address, "news@example.com");
    assert_eq!(setting.secret.expect("a key").as_ref(), "pm-secret-token");
    let stored: Option<String> = laravel::db::table("mail_settings").value("secret").await?;
    assert!(!stored.unwrap_or_default().contains("pm-secret-token"));

    let page = app.get("/admin/settings/email").acting_as(&admin).await;
    assert!(!page.text().contains("pm-secret-token"));
    page.assert_inertia()
        .equals("hasSecret", true)
        .equals("setting.provider", "postmark");

    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("mail_settings.updated"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn mail_3_a_new_provider_needs_its_own_key(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let save = |body: serde_json::Value| {
        app.put("/admin/settings/email")
            .acting_as(&admin)
            .with_session(sudo())
            .json(body)
    };

    save(json!({ "provider": "resend" })).await.assert_invalid(&["secret"]);
    save(json!({ "provider": "resend", "secret": "re_123" }))
        .await
        .assert_redirect();
    // The same provider keeps its saved key.
    save(json!({ "provider": "resend", "from_name": "Acme" }))
        .await
        .assert_redirect();
    let setting = MailSetting::query().first().await?.expect("saved");
    assert_eq!(setting.secret.expect("kept").as_ref(), "re_123");
    // Another one doesn't get it.
    save(json!({ "provider": "sendgrid" }))
        .await
        .assert_invalid(&["secret"]);
    save(json!({ "provider": "mailgun", "secret": "key" }))
        .await
        .assert_invalid(&["domain"]);

    Ok(())
}

#[laravel::test]
async fn mail_4_smtp_servers_must_be_public(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let save = |body: serde_json::Value| {
        app.put("/admin/settings/email")
            .acting_as(&admin)
            .with_session(sudo())
            .json(body)
    };

    save(json!({ "provider": "smtp", "host": "localhost", "port": 587 }))
        .await
        .assert_invalid(&["host"]);
    save(json!({ "provider": "smtp", "host": "10.0.0.5", "port": 587 }))
        .await
        .assert_invalid(&["host"]);
    save(json!({ "provider": "smtp", "host": "smtp.example.com", "port": 6379 }))
        .await
        .assert_invalid(&["port"]);
    save(json!({ "provider": "smtp", "host": "smtp.example.com", "port": 465, "username": "me", "secret": "pw" }))
        .await
        .assert_redirect();

    let setting = MailSetting::query().first().await?.expect("saved");
    assert_eq!(setting.encryption, "tls");

    Ok(())
}

#[laravel::test]
async fn mail_5_email_goes_through_the_saved_provider(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("api.postmarkapp.com/*", json!({ "MessageID": "pm-1" }));
    create!(MailSetting {
        provider: "postmark",
        from_address: "news@example.com",
        from_name: "Example News",
        domain: "",
        region: "",
        host: "",
        port: 0_i64,
        encryption: "",
        username: "",
        secret: Some("pm-secret-token".to_owned()),
    })
    .await?;

    laravel::mail::to("reader@example.com").send(Hello).await?;

    http.assert_sent(|request| {
        request.url() == "https://api.postmarkapp.com/email"
            && request.has_header("x-postmark-server-token", "pm-secret-token")
            && request.data()["To"] == "reader@example.com"
            && request.data()["From"] == "Example News <news@example.com>"
            && request.data()["TextBody"] == "Hi there"
    });
    drop(app);

    Ok(())
}

#[laravel::test]
async fn mail_6_without_a_provider_email_goes_out_as_env_says(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    laravel::mail::to("reader@example.com").send(Hello).await?;

    // `.env` says `log` in tests: written to the log, sent nowhere.
    http.assert_nothing_sent();
    drop(app);

    Ok(())
}

#[laravel::test]
async fn mail_7_a_test_email_goes_to_the_admin(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let admin = admin().await?;

    app.post("/admin/settings/email/test")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();

    mail.assert_sent_where::<TestEmail>(|email| email.has_to(&admin.email));

    Ok(())
}

#[laravel::test]
async fn mail_8_removing_the_provider_hands_email_back_to_env(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    app.put("/admin/settings/email")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "provider": "brevo", "secret": "xkeysib" }))
        .await
        .assert_redirect();

    app.delete("/admin/settings/email")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();

    assert!(MailSetting::query().first().await?.is_none());
    assert!(app::support::mail_providers::saved().await?.is_none());

    Ok(())
}
