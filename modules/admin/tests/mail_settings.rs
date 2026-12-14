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
        .with_session(sudo())
        .await
        .assert_forbidden();

    app.get("/admin/settings/email")
        .acting_as(&admin().await?)
        .with_session(sudo())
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

    let page = app
        .get("/admin/settings/email")
        .acting_as(&admin)
        .with_session(sudo())
        .await;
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

    // The saved password stays with its server and account: moving to another host drops it, so
    // it's never sent to a server someone else picked.
    save(json!({ "provider": "smtp", "host": "smtp.example.com", "port": 465, "username": "me", "from_name": "Acme" }))
        .await
        .assert_redirect();
    let setting = MailSetting::query().first().await?.expect("saved");
    assert_eq!(setting.secret.expect("kept").as_ref(), "pw");
    save(json!({ "provider": "smtp", "host": "smtp.example.org", "port": 465, "username": "me" }))
        .await
        .assert_redirect();
    let setting = MailSetting::query().first().await?.expect("saved");
    assert!(setting.secret.is_none());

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
        position: 0_i64,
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
    assert!(app::support::mail_providers::saved().await?.is_empty());

    Ok(())
}

async fn provider(name: &str, secret: &str, position: i64) -> laravel::Result<MailSetting> {
    create!(MailSetting {
        provider: name,
        from_address: "",
        from_name: "",
        domain: "",
        region: "",
        host: "",
        port: 0_i64,
        encryption: "",
        username: "",
        secret: Some(secret.to_owned()),
        position: position,
    })
    .await
}

#[laravel::test]
async fn mail_9_a_backup_takes_over_at_once_when_the_main_provider_cant_send(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api.postmarkapp.com/*",
            client::response()
                .status(429)
                .json(json!({ "ErrorCode": 429, "Message": "Rate limit" })),
        )
        .with("api.resend.com/*", json!({ "id": "re-1" }));
    provider("postmark", "pm-token", 0).await?;
    provider("resend", "re_key", 1).await?;

    laravel::mail::to("reader@example.com").send(Hello).await?;
    http.assert_sent(|request| request.url() == "https://api.postmarkapp.com/email");
    http.assert_sent(|request| {
        request.url() == "https://api.resend.com/emails" && request.data()["to"][0] == "reader@example.com"
    });

    // The main provider rests for a while: the next email goes straight to the backup.
    laravel::mail::to("reader@example.com").send(Hello).await?;
    assert_eq!(
        http.sent()
            .iter()
            .filter(|request| request.url().contains("postmarkapp"))
            .count(),
        1
    );
    assert_eq!(
        http.sent()
            .iter()
            .filter(|request| request.url().contains("resend"))
            .count(),
        2
    );
    drop(app);

    Ok(())
}

#[laravel::test]
async fn mail_10_a_refused_recipient_isnt_tried_on_the_backups(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api.postmarkapp.com/*",
            client::response()
                .status(422)
                .json(json!({ "ErrorCode": 406, "Message": "You tried to send to a recipient that has been marked as inactive." })),
        )
        .with("api.resend.com/*", json!({ "id": "re-1" }));
    provider("postmark", "pm-token", 0).await?;
    provider("resend", "re_key", 1).await?;

    let error = laravel::mail::to("gone@example.com")
        .send(Hello)
        .await
        .expect_err("refused");
    assert!(app::support::mail_providers::recipient_refused(&error));
    assert!(!http.sent().iter().any(|request| request.url().contains("resend")));
    drop(app);

    Ok(())
}

#[laravel::test]
async fn mail_11_backups_are_added_tested_and_take_over_when_the_main_one_goes(
    app: Application,
) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let admin = admin().await?;
    let add = |body: serde_json::Value| {
        app.post("/admin/settings/email/backups")
            .acting_as(&admin)
            .with_session(sudo())
            .json(body)
    };

    add(json!({ "provider": "resend", "secret": "re_key" }))
        .await
        .assert_invalid(&["provider"]);
    provider("postmark", "pm-token", 0).await?;
    add(json!({ "provider": "resend" })).await.assert_invalid(&["secret"]);
    for _ in 0..3 {
        add(json!({ "provider": "resend", "secret": "re_key" }))
            .await
            .assert_redirect();
    }
    add(json!({ "provider": "brevo", "secret": "xkeysib" }))
        .await
        .assert_invalid(&["provider"]);

    let page = app
        .get("/admin/settings/email")
        .acting_as(&admin)
        .with_session(sudo())
        .await;
    assert!(!page.text().contains("re_key"));
    page.assert_inertia()
        .equals("setting.provider", "postmark")
        .equals("backups.0.setting.provider", "resend")
        .equals("backups.0.hasSecret", true)
        .equals("backups.2.setting.position", 3);

    let backup = MailSetting::query()
        .filter(MailSetting::position.eq(1_i64))
        .first()
        .await?
        .expect("a backup");
    app.post("/admin/settings/email/test")
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "provider": backup.id }))
        .await
        .assert_redirect();
    mail.assert_sent_where::<TestEmail>(|email| email.has_to(&admin.email));

    app.put(format!("/admin/settings/email/backups/{}", backup.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "provider": "resend", "from_name": "Backup" }))
        .await
        .assert_redirect();
    let backup = MailSetting::find_or_fail(backup.id).await?;
    assert_eq!(backup.from_name, "Backup");
    assert_eq!(backup.secret.as_ref().expect("kept").as_ref(), "re_key");

    app.delete("/admin/settings/email")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();
    let saved = app::support::mail_providers::saved().await?;
    assert_eq!(saved.len(), 3);
    assert_eq!(
        saved[0].setting.id, backup.id,
        "the first backup is the main provider now"
    );
    assert_eq!(saved[0].setting.position, 0);

    app.delete(format!("/admin/settings/email/backups/{}", saved[1].setting.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();
    assert_eq!(MailSetting::query().count().await?, 2);
    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("mail_settings.backup_added"))
            .exists()
            .await?
    );

    Ok(())
}

/// The email delivery page checks the sender domain's SPF, DKIM and DMARC over DNS over HTTPS.
#[laravel::test]
async fn mail_12_the_sender_domain_is_checked(app: Application) -> laravel::Result<()> {
    let txt = |data: &str| json!({ "Status": 0, "Answer": [{ "type": 16, "data": data }] });
    let http = client::fake()
        .with(
            "cloudflare-dns.com/dns-query?type=TXT&name=news.example",
            txt("\"v=spf1 include:amazonses.com ~all\""),
        )
        .with(
            "cloudflare-dns.com/dns-query?type=TXT&name=resend._domainkey.news.example",
            txt("\"v=DKIM1; k=rsa; \" \"p=MIGf\""),
        )
        .with(
            "cloudflare-dns.com/dns-query?type=TXT&name=_dmarc.news.example",
            json!({ "Status": 3 }),
        );
    let setting = create!(MailSetting {
        provider: "resend",
        from_address: "hello@news.example",
        from_name: "",
        domain: "",
        region: "",
        host: "",
        port: 0_i64,
        encryption: "",
        username: "",
        secret: Some("re_key".to_owned()),
        position: 0_i64,
    })
    .await?;
    let admin = admin().await?;

    let check: serde_json::Value = app
        .get(format!("/admin/settings/email/domain-check?provider={}", setting.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .json();
    assert_eq!(check["domain"], "news.example");
    assert_eq!(check["spf"]["status"], "found");
    assert_eq!(check["dkim"]["status"], "found");
    assert_eq!(check["dkim"]["value"], "v=DKIM1; k=rsa; p=MIGf");
    assert_eq!(check["dmarc"]["status"], "missing");
    assert_eq!(check["dmarc"]["names"][0], "_dmarc.news.example");
    http.assert_sent(|request| request.header("accept") == Some("application/dns-json"));

    let editor = User::factory().editor().with_two_factor().create().await?;
    app.get("/admin/settings/email/domain-check")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    Ok(())
}
