//! The email module: templates in MJML with versions, the live preview, test sends and the one
//! sending path, which logs every email and keeps marketing email to its rules.

use app::models::User;
use app::modules::email::mjml::Values;
use app::modules::email::models::{Send, Template, Version};
use app::modules::email::sending::{self, DeliverEmail, Outgoing, address_hash};
use app::testing::{set_module_setting, staff_with, with_module};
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
    let template = template("welcome", "transactional").await?;

    app.post(format!("/admin/email/templates/{}/tests", template.id))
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

    Ok(())
}

#[laravel::test]
async fn email_7_marketing_email_needs_an_unsubscribe_link_and_carries_the_headers(app: Application) -> laravel::Result<()> {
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
    };

    assert!(sending::send(outgoing(Values::new().text("name", "Ada"))).await.is_err());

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

#[laravel::test(app = email_off)]
async fn email_8_the_module_can_be_switched_off(app: Application) {
    app.get("/admin/email").await.assert_not_found();
}

fn email_off() -> Application {
    with_module("email", false).create()
}
