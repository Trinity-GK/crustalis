//! The email module: templates in MJML with versions, the live preview, test sends and the one
//! sending path, which logs every email and keeps marketing email to its rules.

use app::models::User;
use app::modules::email::mjml::Values;
use app::modules::email::models::{CompilerSettings, Send, Suppression, Template, Version, WebhookSecret};
use app::modules::email::sending::{self, DeliverEmail, Outgoing, address_hash};
use app::testing::{set_module_setting, staff_with, sudo, with_module};
use base64::Engine as _;
use laravel::http::client;
use laravel::model::update;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{mail, queue};

const MJML: &str = r#"<mjml><mj-body><mj-section><mj-column>
<mj-text color="{{ style.text }}">Hello {{ name }}</mj-text>
<mj-button href="{{ url }}">Open</mj-button>
</mj-column></mj-section></mj-body></mjml>"#;

async fn editor() -> laravel::Result<User> {
    staff_with(&["admin.access", "email.templates"]).await
}

async fn template(key: &str, kind: &str) -> laravel::Result<Template> {
    let template = create!(Template::factory() { key: key, kind: kind }).await?;
    create!(Version {
        template_id: template.id,
        locale: "en",
        subject: "Hi {{ name }}",
        preheader: "",
        mjml: MJML,
        note: "",
        created_by: None::<u64>,
    })
    .await?;
    Ok(template)
}

#[laravel::test]
async fn email_1_only_staff_who_may_edit_templates_see_them(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let other_staff = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.get("/admin/email")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .component("admin/email/Templates");
    app.get("/admin/email").await.assert_redirect_to("/login");
    app.get("/admin/email").acting_as(&other_staff).await.assert_forbidden();
    app.get("/admin/email").acting_as(&customer).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn email_2_a_site_starts_with_templates_in_its_chosen_look(app: Application) -> laravel::Result<()> {
    set_module_setting("email", "look", "announcement").await?;
    let editor = editor().await?;

    app.get("/admin/email").acting_as(&editor).await.assert_ok();
    app.get("/admin/email").acting_as(&editor).await.assert_ok();

    let keys: Vec<String> = Template::query().get().await?.into_iter().map(|template| template.key).collect();
    assert_eq!(keys.len(), 2, "seeded once");
    assert!(keys.contains(&"message".to_owned()) && keys.contains(&"newsletter".to_owned()));
    let newsletter = Template::first_where(Template::key.eq("newsletter")).await?.expect("seeded");
    assert_eq!(newsletter.kind, "marketing");
    let version = newsletter.latest("en").await?.expect("has a version");
    assert!(version.mjml.contains("mj-divider"), "the announcement look");

    Ok(())
}

#[laravel::test]
async fn email_3_saving_refuses_mjml_that_does_not_compile(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    app.post("/admin/email/templates")
        .acting_as(&editor)
        .json(json!({
            "key": "welcome", "name": "Welcome", "kind": "transactional", "locale": "en",
            "subject": "Hi", "mjml": "<mjml>\n<mj-body>\n<mj-section foo=></mj-section></mj-body></mjml>",
        }))
        .await
        .assert_invalid(&["mjml"]);
    app.post("/admin/email/templates")
        .acting_as(&editor)
        .json(json!({
            "key": "Bad Key", "name": "Welcome", "kind": "transactional", "locale": "en",
            "subject": "Hi", "mjml": MJML,
        }))
        .await
        .assert_invalid(&["key"]);
    assert_eq!(Template::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn email_4_each_save_is_a_version_and_restoring_copies_an_old_one(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    app.post("/admin/email/templates")
        .acting_as(&editor)
        .json(json!({
            "key": "welcome", "name": "Welcome", "kind": "transactional", "locale": "en",
            "subject": "Hi {{ name }}", "mjml": MJML, "note": "First",
        }))
        .await
        .assert_redirect();
    let template = Template::first_where(Template::key.eq("welcome")).await?.expect("created");
    app.assert_database_has("audit_logs", json!({ "event": "email.template_created", "subject_id": template.id }))
        .await;

    app.put(format!("/admin/email/templates/{}", template.id))
        .acting_as(&editor)
        .json(json!({
            "name": "Welcome", "kind": "transactional", "locale": "en",
            "subject": "Welcome {{ name }}", "mjml": MJML.replace("Hello", "Hey"),
            // The editor sends its blank fields as empty strings.
            "preheader": "", "note": "",
        }))
        .await
        .assert_redirect();
    let first = Version::first_where(Version::note.eq("First")).await?.expect("kept");
    assert_eq!(template.latest("en").await?.expect("saved").subject, "Welcome {{ name }}");

    app.post(format!("/admin/email/templates/{}/restorations", template.id))
        .acting_as(&editor)
        .json(json!({ "version": first.id }))
        .await
        .assert_redirect();
    let current = template.latest("en").await?.expect("restored");
    assert_eq!((current.subject.as_str(), current.mjml.as_str()), ("Hi {{ name }}", MJML));
    assert_eq!(Version::query().count().await?, 3, "nothing was overwritten");

    app.get(format!("/admin/email/templates/{}/edit?locale=en", template.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .component("admin/email/Template")
        .satisfies("history", |history: Vec<serde_json::Value>| history.len() == 3)
        .satisfies("variables", |names: Vec<String>| names == ["name", "url"]);

    Ok(())
}

#[laravel::test]
async fn email_5_the_preview_uses_the_style_and_escapes_sample_values(app: Application) -> laravel::Result<()> {
    set_module_setting("email", "text", "#123456").await?;
    let editor = editor().await?;

    app.post("/admin/email/previews")
        .acting_as(&editor)
        .json(json!({ "mjml": MJML, "subject": "Hi {{ name }}", "preheader": "", "values": { "name": "<b>Ada</b>" } }))
        .await
        .assert_ok()
        .assert_json_path("subject", "Hi <b>Ada</b>")
        .assert_json_path("variables", json!(["name", "url"]))
        .assert_json_path("problems", json!([]))
        .assert_json_path_where("html", |html: String| {
            html.contains("#123456") && html.contains("Hello &lt;b&gt;Ada&lt;/b&gt;") && html.contains("[url]")
        });

    app.post("/admin/email/previews")
        .acting_as(&editor)
        .json(json!({ "mjml": "<mjml>\n<mj-body>\n<mj-section>" }))
        .await
        .assert_ok()
        .assert_json_count_at("problems", 1);

    Ok(())
}

#[laravel::test]
async fn email_6_a_test_goes_to_the_staff_member_and_is_logged(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let editor = editor().await?;
    let welcome = template("welcome", "transactional").await?;

    app.post(format!("/admin/email/templates/{}/tests", welcome.id))
        .acting_as(&editor)
        .json(json!({ "locale": "en", "values": { "name": "Ada" } }))
        .await
        .assert_redirect();

    queue.assert_pushed_where::<DeliverEmail>(|job| {
        job.to == editor.email && job.subject == "Hi Ada" && job.html.contains("Hello Ada") && job.unsubscribe_url.is_none()
    });
    let log = Send::query().first().await?.expect("logged");
    assert_eq!(
        (log.source.as_str(), log.status.as_str(), log.address_hash.as_str()),
        ("test", "queued", address_hash(&editor.email).as_str())
    );

    // Marketing email has to show a postal address (CAN-SPAM), so without one nothing goes out.
    let news = template("news", "marketing").await?;
    app.post(format!("/admin/email/templates/{}/tests", news.id))
        .acting_as(&editor)
        .json(json!({ "locale": "en" }))
        .await
        .assert_redirect();
    assert_eq!(Send::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn email_7_marketing_email_carries_an_unsubscribe_link_and_the_headers(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let queue = queue::fake();
    template("news", "marketing").await?;
    let outgoing = |values: Values| Outgoing {
        to: "Ada@Example.com".to_owned(),
        user_id: None,
        template: "news".to_owned(),
        locale: "en".to_owned(),
        values,
        source: "newsletter".to_owned(),
        ..Outgoing::default()
    };

    set_module_setting("email", "postal_address", "1 Main Street").await?;

    let log = sending::send(outgoing(
        Values::new().text("name", "Ada").text("unsubscribe_url", "https://example.com/u/1"),
    ))
    .await?;
    assert_eq!(log.address_hash, address_hash("ada@example.com"), "addresses are hashed, not kept");

    let pushed = queue.pushed::<DeliverEmail>();
    let job = pushed.first().expect("queued").job().clone();
    app.job(job).await.assert_succeeded();
    mail.assert_sent_where::<DeliverEmail>(|sent| {
        sent.has_to("Ada@Example.com")
            && sent.text().is_some_and(|text| text.contains("Hello Ada"))
            && sent
                .headers()
                .iter()
                .any(|(name, value)| name == "List-Unsubscribe" && value == "<https://example.com/u/1>")
    });
    assert_eq!(Send::find_or_fail(log.id).await?.status, "sent");

    Ok(())
}

/// The assistant lists, checks and saves templates through the editor's rules; nothing sends.
#[laravel::test]
async fn email_tools_list_check_and_save_but_never_send(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    template("welcome", "transactional").await?;
    let staff = staff_with(&["admin.access"]).await?;
    assert!(app::tools::call(&staff, &config, true, "email_templates", json!({})).await.is_err());

    let editor = editor().await?;
    let tools = app::tools::offered(&editor, &config, true).await?;
    assert!(tools.iter().all(|tool| !tool.name.contains("send")));

    let listed = app::tools::call(&editor, &config, false, "email_templates", json!({})).await.unwrap();
    assert_eq!(listed["templates"][0]["variables"], json!(["name", "url"]));

    let checked = app::tools::call(&editor, &config, false, "email_template_check", json!({ "mjml": "<mjml>
<mj-body>
<mj-section foo=></mj-section></mj-body></mjml>" }))
        .await
        .unwrap();
    assert_eq!((checked["compiles"].clone(), checked["problems"][0]["line"].clone()), (json!(false), json!(3)));

    let saved = app::tools::call(
        &editor,
        &config,
        true,
        "email_template_save",
        json!({ "key": "welcome", "name": "Welcome", "kind": "transactional", "locale": "ja", "subject": "ようこそ", "mjml": MJML }),
    )
    .await
    .unwrap();
    assert_eq!(saved["locale"], "ja");
    let welcome = Template::first_where(Template::key.eq("welcome")).await?.expect("kept");
    assert_eq!(welcome.latest("ja").await?.expect("a Japanese version").subject, "ようこそ");
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "email.template_updated", "subject_id": welcome.id, "actor_id": editor.id }),
    )
    .await;

    let refused = app::tools::call(
        &editor,
        &config,
        true,
        "email_template_save",
        json!({ "key": "broken", "name": "Broken", "kind": "transactional", "locale": "en", "subject": "x", "mjml": "<mjml><mj-body><mj-section>" }),
    )
    .await
    .unwrap_err();
    assert!(refused.starts_with("That wasn't saved. mjml:"), "{refused}");

    Ok(())
}

fn to_ada(template: &str, source: &str) -> Outgoing {
    Outgoing {
        to: "Ada@Example.com".to_owned(),
        user_id: None,
        template: template.to_owned(),
        locale: "en".to_owned(),
        values: Values::new().text("name", "Ada"),
        source: source.to_owned(),
        ..Outgoing::default()
    }
}

/// Marketing email stops at any suppression of the address; transactional email only at one for
/// all email (a bounce or a complaint), never at an unsubscribe.
#[laravel::test]
async fn email_9_the_suppression_list_keeps_email_from_an_address(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    template("receipt", "transactional").await?;
    template("news", "marketing").await?;
    set_module_setting("email", "postal_address", "1 Main Street").await?;
    let ada = address_hash("ada@example.com");

    Suppression::add(&ada, "source:newsletter", "unsubscribed", "unsubscribe").await?;
    assert_eq!(sending::send(to_ada("news", "newsletter")).await?.status, "suppressed");
    assert_eq!(sending::send(to_ada("news", "plugin:digest")).await?.status, "queued");

    Suppression::add(&ada, "marketing", "unsubscribed", "unsubscribe").await?;
    let refused = sending::send(to_ada("news", "plugin:digest")).await?;
    assert_eq!(
        (refused.status.as_str(), refused.error.as_deref()),
        ("suppressed", Some("On the suppression list (unsubscribed)"))
    );
    assert_eq!(sending::send(to_ada("receipt", "core")).await?.status, "queued");

    Suppression::add(&ada, "all", "bounced", "postmark").await?;
    assert_eq!(sending::send(to_ada("receipt", "core")).await?.status, "suppressed");
    assert_eq!(queue.pushed::<DeliverEmail>().len(), 2, "only what wasn't suppressed is sent");

    Ok(())
}

/// The module's unsubscribe link: opening it asks, a click (or a mail app's one-click POST)
/// unsubscribes, and a link made for another address doesn't work.
#[laravel::test]
async fn email_10_the_unsubscribe_link_asks_then_suppresses(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    template("news", "marketing").await?;
    set_module_setting("email", "postal_address", "1 Main Street").await?;
    sending::send(to_ada("news", "plugin:digest")).await?;
    let job = queue.pushed::<DeliverEmail>().first().expect("queued").job().clone();
    let url = job.unsubscribe_url.expect("the module's own link");
    let path = format!("/email/unsubscribe/{}", url.split("/email/unsubscribe/").nth(1).unwrap());

    app.get(&path)
        .await
        .assert_inertia()
        .component("email/Unsubscribe")
        .equals("offersThis", true)
        .equals("stopped", json!(null));
    assert_eq!(Suppression::query().count().await?, 0, "opening the link changes nothing");

    app.post(&path).json(json!({ "scope": "this" })).await.assert_redirect_to(&path);
    let stopped = Suppression::query().first().await?.expect("suppressed");
    assert_eq!(
        (stopped.address_hash, stopped.scope.as_str(), stopped.reason.as_str()),
        (address_hash("ada@example.com"), "source:plugin:digest", "unsubscribed")
    );
    app.get(&path).await.assert_inertia().equals("stopped", "this");

    // A mail app's one-click unsubscribe stops all marketing email when that's all the link offers.
    set_module_setting("email", "unsubscribe_offers", "all").await?;
    app.post(&path)
        .header("content-type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click".to_owned())
        .await
        .assert_redirect();
    assert_eq!(Suppression::query().filter(Suppression::scope.eq("marketing")).count().await?, 1);

    let forged = path.replacen(&address_hash("ada@example.com"), &address_hash("bo@example.com"), 1);
    app.get(&forged).await.assert_not_found();
    app.post(&forged).json(json!({ "scope": "all" })).await.assert_not_found();
    assert_eq!(Suppression::query().count().await?, 2);

    Ok(())
}

/// Saves `secret` for `provider`'s bounce webhook.
async fn bounce_secret(provider: &str, secret: &str) -> laravel::Result<()> {
    create!(WebhookSecret {
        provider: provider,
        secret: secret.to_owned(),
    })
    .await?;
    Ok(())
}

/// A provider saved under Settings → Email delivery: the main one at position 0, backups after.
async fn saved_provider(provider: &str, position: i64) -> laravel::Result<()> {
    create!(app::models::MailSetting {
        provider: provider,
        from_address: "",
        from_name: "",
        domain: "",
        region: "",
        host: "",
        port: 0_i64,
        encryption: "",
        username: "",
        secret: Some("key".to_owned()),
        position: position,
    })
    .await?;
    Ok(())
}

fn basic(password: &str) -> String {
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("postmark:{password}")))
}

/// A signed Postmark hard bounce suppresses the address and marks the email; the next send to it is
/// refused and logged. Unsigned reports, and any before a secret is saved, are turned away.
#[laravel::test]
async fn email_11_a_provider_bounce_suppresses_the_address(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    template("receipt", "transactional").await?;
    let mut sent = sending::send(to_ada("receipt", "core")).await?;
    update!(sent { status: "sent", provider_message_id: Some("pm-1".to_owned()) }).await?;
    let report = json!({ "RecordType": "Bounce", "Type": "HardBounce", "Email": "ada@example.com", "MessageID": "pm-1" });
    let post = |authorization: String| {
        app.post("/email/webhooks/postmark")
            .header("authorization", authorization)
            .header("content-type", "application/json")
            .body(report.to_string())
    };

    post(basic("s3cret")).await.assert_not_found();
    bounce_secret("postmark", "s3cret").await?;
    post(basic("wrong")).await.assert_status(401);
    assert_eq!(Suppression::query().count().await?, 0);

    post(basic("s3cret")).await.assert_no_content();
    assert_eq!(Send::find_or_fail(sent.id).await?.status, "bounced");
    let suppression = Suppression::query().first().await?.expect("suppressed");
    assert_eq!(
        (suppression.scope.as_str(), suppression.reason.as_str(), suppression.source.as_str()),
        ("all", "bounced", "postmark")
    );
    assert_eq!(sending::send(to_ada("receipt", "core")).await?.status, "suppressed");

    Ok(())
}

/// A backup provider reports bounces through its own webhook, checked with its own secret.
#[laravel::test]
async fn email_21_each_provider_has_its_own_webhook_secret(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    template("receipt", "transactional").await?;
    saved_provider("resend", 0).await?;
    saved_provider("postmark", 1).await?;
    bounce_secret("resend", "whsec_c2VjcmV0").await?;
    let mut sent = sending::send(to_ada("receipt", "core")).await?;
    update!(sent { status: "sent", provider_message_id: Some("pm-9".to_owned()) }).await?;
    let report = json!({ "RecordType": "Bounce", "Type": "HardBounce", "Email": "ada@example.com", "MessageID": "pm-9" });
    let post = |password: &str| {
        app.post("/email/webhooks/postmark")
            .header("authorization", basic(password))
            .header("content-type", "application/json")
            .body(report.to_string())
    };

    post("whsec_c2VjcmV0").await.assert_not_found();
    bounce_secret("postmark", "pm-pass").await?;
    post("whsec_c2VjcmV0").await.assert_status(401);
    post("pm-pass").await.assert_no_content();
    assert_eq!(Send::find_or_fail(sent.id).await?.status, "bounced");

    Ok(())
}

/// Soft bounces only suppress once there are as many in 30 days as the site allows.
#[laravel::test]
async fn email_12_soft_bounces_suppress_once_they_repeat(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    template("receipt", "transactional").await?;
    bounce_secret("brevo", "tok").await?;
    for id in ["b1", "b2", "b3"] {
        let mut sent = sending::send(to_ada("receipt", "core")).await?;
        update!(sent { status: "sent", provider_message_id: Some(id.to_owned()) }).await?;
    }

    for (id, suppressed) in [("b1", 0), ("b2", 0), ("b3", 1)] {
        app.post("/email/webhooks/brevo")
            .header("authorization", "Bearer tok")
            .header("content-type", "application/json")
            .body(json!({ "event": "soft_bounce", "email": "ada@example.com", "message-id": format!("<{id}>") }).to_string())
            .await
            .assert_no_content();
        assert_eq!(Suppression::query().count().await?, suppressed, "after {id}");
    }
    assert_eq!(Send::query().filter(Send::status.eq("soft_bounced")).count().await?, 3);

    Ok(())
}

async fn manager() -> laravel::Result<User> {
    staff_with(&["admin.access", "email.manage"]).await
}

/// Staff with `email.manage` find an address by typing it, add one and take it off; the audit log
/// names the hash, not the address.
#[laravel::test]
async fn email_13_staff_manage_the_suppression_list(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    app.get("/admin/email/suppressions").acting_as(&editor().await?).await.assert_forbidden();

    app.post("/admin/email/suppressions")
        .acting_as(&manager)
        .json(json!({ "address": "Ada@Example.com", "scope": "all" }))
        .await
        .assert_redirect();
    app.post("/admin/email/suppressions")
        .acting_as(&manager)
        .json(json!({ "address": "not an address", "scope": "all" }))
        .await
        .assert_invalid(&["address"]);
    let audit: Vec<String> = laravel::db::table("audit_logs")
        .filter(laravel::db::col("event").eq("email.suppression_added"))
        .pluck("description")
        .await?;
    assert_eq!(audit.len(), 1);
    assert!(!audit[0].to_lowercase().contains("ada@example.com"));

    app.get("/admin/email/suppressions?search=ada@example.com")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/email/Suppressions")
        .equals("suppressions.total", 1);
    app.get("/admin/email/suppressions?search=bo@example.com")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("suppressions.total", 0);

    let suppression = Suppression::query().first().await?.expect("added");
    assert_eq!(suppression.reason, "manual");
    app.delete(format!("/admin/email/suppressions/{}", suppression.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    assert_eq!(Suppression::query().count().await?, 0);
    app.assert_database_has("audit_logs", json!({ "event": "email.suppression_removed" })).await;

    Ok(())
}

/// The sending log filters by status; bounce settings keep secrets encrypted and out of the page.
#[laravel::test]
async fn email_14_the_sending_log_and_bounce_settings(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    template("receipt", "transactional").await?;
    sending::send(to_ada("receipt", "core")).await?;
    Suppression::add(&address_hash("ada@example.com"), "all", "manual", "admin").await?;
    sending::send(to_ada("receipt", "core")).await?;
    let manager = manager().await?;

    app.get("/admin/email/sends?status=suppressed")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/email/Sends")
        .equals("sends.total", 1)
        .equals("week.sent", 1);

    saved_provider("resend", 0).await?;
    saved_provider("postmark", 1).await?;
    saved_provider("smtp", 2).await?;
    app.put("/admin/email/bounces")
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "webhook_secrets": { "resend": "whsec_c2VjcmV0" }, "mailbox_host": "", "mailbox_port": 993 }))
        .await
        .assert_redirect();
    let page = app.get("/admin/email/bounces").acting_as(&manager).with_session(sudo()).await;
    page.assert_inertia()
        .equals("webhooks.0.provider", "resend")
        .equals("webhooks.0.main", true)
        .equals("webhooks.0.hasSecret", true)
        .equals("webhooks.1.provider", "postmark")
        .equals("webhooks.1.hasSecret", false)
        .equals("usesSmtp", true);
    assert!(!page.text().contains("whsec_c2VjcmV0"), "secrets never go back to the browser");
    let stored: Vec<String> = laravel::db::table("email_webhook_secrets").pluck("secret").await?;
    assert!(!stored[0].contains("whsec_c2VjcmV0"), "stored encrypted");

    app.put("/admin/email/bounces")
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "webhook_secrets": { "resend": "", "postmark": "pm-pass" }, "mailbox_port": 993 }))
        .await
        .assert_redirect();
    assert_eq!(WebhookSecret::of("resend").await?.as_deref(), Some("whsec_c2VjcmV0"), "empty keeps it");
    assert_eq!(WebhookSecret::of("postmark").await?.as_deref(), Some("pm-pass"));
    app.put("/admin/email/bounces")
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "webhook_secrets": { "smtp": "x" }, "mailbox_port": 993 }))
        .await
        .assert_invalid(&["webhook_secrets"]);
    app.put("/admin/email/bounces")
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "webhook_secrets": { "resend": "whsec_" }, "mailbox_port": 993 }))
        .await
        .assert_invalid(&["webhook_secrets"]);
    // It holds secrets: the password first.
    app.put("/admin/email/bounces")
        .acting_as(&manager)
        .json(json!({ "mailbox_port": 993 }))
        .await
        .assert_status(423);

    // The mailbox password stays with its server and account.
    app.put("/admin/email/bounces")
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "mailbox_host": "imap.example.com", "mailbox_port": 993, "mailbox_username": "bounces", "mailbox_password": "pw" }))
        .await
        .assert_redirect();
    app.put("/admin/email/bounces")
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "mailbox_host": "imap.example.com", "mailbox_port": 993, "mailbox_username": "bounces" }))
        .await
        .assert_redirect();
    let saved = app::modules::email::models::BounceSettings::current().await?.unwrap();
    assert_eq!(saved.mailbox_password_text(), "pw");
    app.put("/admin/email/bounces")
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "mailbox_host": "imap.example.org", "mailbox_port": 993, "mailbox_username": "bounces" }))
        .await
        .assert_redirect();
    let saved = app::modules::email::models::BounceSettings::current().await?.unwrap();
    assert_eq!(saved.mailbox_password_text(), "");

    app.put("/admin/email/bounces")
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "remove_secrets": ["resend"], "mailbox_port": 993 }))
        .await
        .assert_redirect();
    assert!(WebhookSecret::of("resend").await?.is_none());
    assert!(WebhookSecret::of("postmark").await?.is_some());
    app.assert_database_has("audit_logs", json!({ "event": "email.bounce_settings_updated" })).await;

    Ok(())
}

/// A person's sends and suppressions are in their data export; deleting their account deletes the
/// sends but keeps the suppression, which is only a hash. Old log entries are pruned.
#[cfg(module = "accounts")]
#[laravel::test]
async fn email_15_the_log_is_exported_forgotten_and_pruned(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    template("receipt", "transactional").await?;
    let ada = create!(User::factory() { email: "ada@example.com", password: "Correct-Horse-42" }).await?;
    sending::send(Outgoing { user_id: Some(ada.id), ..to_ada("receipt", "core") }).await?;
    Suppression::add(&address_hash("ada@example.com"), "marketing", "unsubscribed", "unsubscribe").await?;

    let export = app.get("/settings/account/export").acting_as(&ada).with_session(sudo()).await;
    let data: serde_json::Value = serde_json::from_str(&export.text())?;
    assert_eq!(data["modules"]["email"]["sends"][0]["status"], "queued");
    assert_eq!(data["modules"]["email"]["suppressions"][0]["scope"], "marketing");

    app.delete("/settings/account")
        .acting_as(&ada)
        .form([("password", "Correct-Horse-42")])
        .await
        .assert_redirect_to("/");
    assert_eq!(Send::query().count().await?, 0);
    assert_eq!(Suppression::query().count().await?, 1, "the suppression stays, as a hash");

    app.freeze_time();
    sending::send(to_ada("receipt", "core")).await?;
    app.travel(91.days());
    let recent = sending::send(to_ada("receipt", "core")).await?;
    app.command("email:prune").await.assert_successful();
    let left: Vec<u64> = Send::query().get().await?.into_iter().map(|send| send.id).collect();
    assert_eq!(left, vec![recent.id]);

    Ok(())
}

/// A provider that refuses the address itself (Postmark's inactive recipient, an SMTP 550) is a
/// hard bounce at once: the address is suppressed, the job isn't retried, and nothing more is sent.
#[laravel::test]
async fn email_16_a_refused_recipient_is_suppressed_at_once(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let http = laravel::http::client::fake().with(
        "api.postmarkapp.com/*",
        laravel::http::client::response()
            .status(422)
            .json(serde_json::json!({ "ErrorCode": 406, "Message": "Inactive recipient" })),
    );
    create!(app::models::MailSetting {
        provider: "postmark",
        from_address: "",
        from_name: "",
        domain: "",
        region: "",
        host: "",
        port: 0_i64,
        encryption: "",
        username: "",
        secret: Some("pm-token".to_owned()),
        position: 0_i64,
    })
    .await?;
    template("receipt", "transactional").await?;

    let log = sending::send(to_ada("receipt", "core")).await?;
    let job = queue.pushed::<DeliverEmail>().first().expect("queued").job().clone();
    app.job(job).await.assert_succeeded();

    let log = Send::find_or_fail(log.id).await?;
    assert_eq!(log.status, "bounced");
    assert!(log.error.unwrap_or_default().contains("Inactive recipient"));
    let suppression = Suppression::query().first().await?.expect("suppressed");
    assert_eq!((suppression.scope.as_str(), suppression.reason.as_str()), ("all", "bounced"));

    let next = sending::send(to_ada("receipt", "core")).await?;
    assert_eq!(next.status, "suppressed");
    assert_eq!(queue.pushed::<DeliverEmail>().len(), 1, "nothing more goes to the address");
    http.assert_sent_count(1);

    Ok(())
}

/// The main provider, faked: what it was asked to send.
async fn postmark() -> laravel::Result<laravel::http::client::HttpFake> {
    let http = laravel::http::client::fake().with("api.postmarkapp.com/*", json!({ "MessageID": "pm-1" }));
    create!(app::models::MailSetting {
        provider: "postmark",
        from_address: "",
        from_name: "",
        domain: "",
        region: "",
        host: "",
        port: 0_i64,
        encryption: "",
        username: "",
        secret: Some("pm-token".to_owned()),
        position: 0_i64,
    })
    .await?;
    Ok(http)
}

#[cfg(module = "accounts")]
const RESET_URL: &str = "https://example.com/reset-password/secret-token?email=ada%40example.com";

/// Sends a password reset (the accounts module's) and returns what the provider received.
#[cfg(module = "accounts")]
async fn reset_email(http: &laravel::http::client::HttpFake) -> laravel::Result<serde_json::Value> {
    mail::to("ada@example.com")
        .send(cms_module_accounts::mail::ResetPasswordEmail {
            url: RESET_URL.to_owned(),
            token: "secret-token".to_owned(),
            locale: "en".to_owned(),
        })
        .await?;
    let sent = http.sent();
    let request = sent.last().expect("sent to the provider");
    let body = request.data().clone();
    let headers = body["Headers"].to_string();
    assert!(!headers.contains("X-Cms-Core-Mail"), "the marker never leaves: {headers}");
    assert!(!headers.contains("secret-token"));
    Ok(body)
}

#[cfg(module = "accounts")]
#[laravel::test]
async fn email_17_account_emails_come_in_the_site_style(app: Application) -> laravel::Result<()> {
    let http = postmark().await?;
    set_module_setting("email", "footer", "Sent by the Example Society").await?;

    let body = reset_email(&http).await?;
    assert_eq!(body["Subject"], "Reset your password");
    let html = body["HtmlBody"].as_str().unwrap_or_default();
    assert!(html.contains("Sent by the Example Society"), "the site's footer");
    assert!(html.contains("Reset password") && html.contains(RESET_URL), "the wording and the link");
    assert!(body["TextBody"].as_str().unwrap_or_default().contains(RESET_URL));
    drop(app);

    Ok(())
}

#[cfg(module = "accounts")]
#[laravel::test]
async fn email_20_a_site_may_keep_the_built_in_account_emails(app: Application) -> laravel::Result<()> {
    let http = postmark().await?;
    set_module_setting("email", "footer", "Sent by the Example Society").await?;
    set_module_setting("email", "core_mail", "builtin").await?;

    let body = reset_email(&http).await?;
    let html = body["HtmlBody"].as_str().unwrap_or_default();
    assert!(!html.contains("Sent by the Example Society"));
    assert!(html.contains(RESET_URL));
    drop(app);

    Ok(())
}

#[cfg(module = "accounts")]
#[laravel::test]
async fn email_18_staff_may_rewrite_account_emails_but_not_lose_the_link(app: Application) -> laravel::Result<()> {
    let http = postmark().await?;
    set_module_setting("email", "core_mail", "editable").await?;
    app::support::settings::put("site_name", "Greenhouse").await?;
    let editor = editor().await?;

    app.get("/admin/email").acting_as(&editor).await.assert_ok();
    let reset = Template::first_where(Template::key.eq("core.reset-password")).await?.expect("seeded");
    assert_eq!(Template::query().filter(Template::key.like("core.%")).count().await?, 4);

    let rewritten = MJML.replace("Hello {{ name }}", "Forgot it again? {{ intro }}");
    let save = |mjml: String| {
        app.put(format!("/admin/email/templates/{}", reset.id))
            .acting_as(&editor)
            .json(json!({
                "name": reset.name, "kind": "transactional", "locale": "en",
                "subject": "New password for {{ style.site }}", "mjml": mjml,
            }))
    };
    save(rewritten.replace("{{ url }}", "https://example.com")).await.assert_invalid(&["mjml"]);
    save(rewritten.clone()).await.assert_redirect();
    app.post("/admin/email/templates")
        .acting_as(&editor)
        .json(json!({
            "key": "core.welcome", "name": "Welcome", "kind": "transactional", "locale": "en",
            "subject": "Hi", "mjml": MJML,
        }))
        .await
        .assert_invalid(&["key"]);

    let body = reset_email(&http).await?;
    let html = body["HtmlBody"].as_str().unwrap_or_default();
    assert!(html.contains("Forgot it again?") && html.contains(RESET_URL));
    // The site's own name, not the label staff gave it under Admin → Sites.
    assert_eq!(body["Subject"], "New password for Greenhouse");

    // A version that can't be rendered still lets the person in, with the built-in email.
    create!(Version {
        template_id: reset.id,
        locale: "en",
        subject: "Broken",
        preheader: "",
        mjml: "<mjml><mj-body><mj-section foo=></mj-section></mj-body></mjml>",
        note: "",
        created_by: None::<u64>,
    })
    .await?;
    let body = reset_email(&http).await?;
    assert_eq!(body["Subject"], "Reset your password");
    assert!(body["HtmlBody"].as_str().unwrap_or_default().contains(RESET_URL));

    Ok(())
}

#[cfg(module = "accounts")]
#[laravel::test(app = email_off)]
async fn email_19_account_emails_need_no_email_module(app: Application) -> laravel::Result<()> {
    let http = postmark().await?;

    let body = reset_email(&http).await?;
    assert_eq!(body["Subject"], "Reset your password");
    assert!(body["HtmlBody"].as_str().unwrap_or_default().contains(RESET_URL));
    drop(app);

    Ok(())
}

#[laravel::test(app = email_off)]
async fn email_8_the_module_can_be_switched_off(app: Application) {
    app.get("/admin/email").await.assert_not_found();
}

fn email_off() -> Application {
    with_module("email", false).create()
}

/// With the MJML API chosen, the API compiles templates: its errors refuse a save, its HTML is
/// what's sent (once per source, then from the cache), and when it can't be reached the built-in
/// compiler takes over. Saving the choice checks the id and secret with the API.
#[laravel::test]
async fn email_22_the_mjml_api_can_compile_instead(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let choose = |secret: &str| {
        app.put("/admin/email/compiler")
            .acting_as(&manager)
            .json(json!({ "compiler": "api", "api_app_id": "app-1", "api_secret": secret }))
    };

    let refusing = client::fake().with("api.mjml.io/*", 401);
    choose("wrong").await.assert_invalid(&["api_secret"]);
    refusing.assert_sent_count(1);

    let api = client::fake().with(
        "api.mjml.io/*",
        client::sequence()
            .push(json!({ "html": "<html><body></body></html>", "errors": [] }))
            .push(json!({ "html": "", "errors": [{ "line": 3, "message": "mj-foo is not a component" }] }))
            .push(json!({ "html": "<html><body><p>From the API, {{ name }}</p></body></html>", "errors": [] })),
    );
    choose("right").await.assert_redirect();
    let saved = CompilerSettings::current().await?.expect("saved");
    assert_eq!(saved.api(), Some(("app-1".to_owned(), "right".to_owned())));
    app.assert_database_has("audit_logs", json!({ "event": "email.compiler_updated" })).await;
    app.get("/admin/email/compiler")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("settings.hasSecret", true)
        .missing("settings.apiSecret");

    let editor = editor().await?;
    app.post("/admin/email/templates")
        .acting_as(&editor)
        .json(json!({
            "key": "welcome", "name": "Welcome", "kind": "transactional", "locale": "en",
            "subject": "Hi", "mjml": MJML,
        }))
        .await
        .assert_invalid(&["mjml"]);

    let queue = queue::fake();
    template("receipt", "transactional").await?;
    sending::send(to_ada("receipt", "core")).await?;
    sending::send(to_ada("receipt", "core")).await?;
    let sent = queue.pushed::<DeliverEmail>();
    assert!(sent[0].job().html.contains("From the API, Ada"));
    assert!(sent[1].job().html.contains("From the API, Ada"));
    api.assert_sent_count(3);

    let unreachable = client::fake().with("api.mjml.io/*", client::failed_connection());
    let other = create!(Version {
        template_id: Template::first_where(Template::key.eq("receipt")).await?.expect("made").id,
        locale: "en",
        subject: "Hi again",
        preheader: "",
        mjml: MJML.replace("Hello", "Hello again"),
        note: "",
        created_by: None::<u64>,
    })
    .await?;
    assert!(other.id > 0);
    sending::send(to_ada("receipt", "core")).await?;
    let fallback = queue.pushed::<DeliverEmail>();
    assert!(fallback[2].job().html.contains("Hello again Ada"), "the built-in compiler took over");
    unreachable.assert_sent_count(1);

    Ok(())
}

/// "Did this person get it?": the log is searched by the whole address, matched by its hash, and
/// each row links to its template.
#[laravel::test]
async fn email_22_the_sending_log_finds_an_address_and_links_templates(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let receipt = template("receipt", "transactional").await?;
    sending::send(to_ada("receipt", "core")).await?;
    sending::send(Outgoing {
        to: "grace@example.com".to_owned(),
        ..to_ada("receipt", "core")
    })
    .await?;
    let manager = manager().await?;

    app.get("/admin/email/sends?address=%20ADA@example.com")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("sends.total", 1)
        .equals("sends.data.0.templateId", receipt.id)
        .equals("filters.address", "ADA@example.com");
    app.get("/admin/email/sends?address=nobody@example.com")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("sends.total", 0);

    Ok(())
}
