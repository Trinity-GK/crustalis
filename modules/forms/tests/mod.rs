//! The forms module: staff build forms, editors put them on pages, visitors send them to the inbox.

use app::models::User;
use cms_module_pages::models::Page;
use app::modules::contact::mail::ContactMessageEmail;
use app::modules::contact::models::ContactMessage;
use app::modules::forms::models::Form;
use app::support::honeypot;
use app::testing::{staff_with, with_module};
use laravel::http::client;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

/// A token issued long enough ago to pass the honeypot's timing check.
fn form_token() -> String {
    let issued = laravel::now().timestamp().as_second() - 10;
    laravel::crypt::encrypt_string(&issued.to_string()).unwrap()
}

fn quote_form() -> serde_json::Value {
    json!({
        "name": "Quote request",
        "slug": "quote",
        "fields": [
            { "label": "Your name", "kind": "text", "required": true },
            { "label": "Email", "kind": "email", "required": true },
            { "label": "Budget", "kind": "choice", "options": ["Small", " Large ", ""] },
            { "label": "Seats", "kind": "number" },
            { "label": "Newsletter", "kind": "checkbox" },
            { "label": "Details", "kind": "longText", "help": "Anything else?" }
        ],
        "success_message": "Thanks, we'll be in touch.",
        "notify": "sales@acme.test, Boss@Acme.test"
    })
}

async fn manager() -> laravel::Result<User> {
    staff_with(&["admin.access", "forms.manage"]).await
}

async fn quote(app: &Application) -> laravel::Result<Form> {
    app.post("/admin/forms")
        .acting_as(&manager().await?)
        .json(quote_form())
        .await
        .assert_redirect_to("/admin/forms");
    Ok(Form::first_where(Form::slug.eq("quote")).await?.expect("it was created"))
}

#[laravel::test]
async fn forms_1_staff_create_edit_and_delete_forms(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let form = quote(&app).await?;

    let fields = form.questions();
    let keys: Vec<_> = fields.iter().map(|field| field.key.as_str()).collect();
    assert_eq!(keys, ["your_name", "email", "budget", "seats", "newsletter", "details"]);
    assert_eq!(fields[2].options, ["Small", "Large"]);
    assert_eq!(form.notify_addresses(), ["sales@acme.test", "boss@acme.test"]);
    app.assert_database_has("audit_logs", json!({ "event": "form.created", "subject_id": form.id }))
        .await;

    app.get(format!("/admin/forms/{}/edit", form.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/forms/Form")
        .equals("fields.1.key", "email");

    let mut renamed = quote_form();
    renamed["name"] = json!("Quotes");
    app.put(format!("/admin/forms/{}", form.id))
        .acting_as(&manager)
        .json(renamed)
        .await
        .assert_redirect();
    assert_eq!(Form::find_or_fail(form.id).await?.name, "Quotes");

    app.delete(format!("/admin/forms/{}", form.id))
        .acting_as(&manager)
        .await
        .assert_redirect_to("/admin/forms");
    assert_eq!(Form::query().count().await?, 0);
    app.assert_database_has("audit_logs", json!({ "event": "form.deleted", "subject_id": form.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn forms_2_forms_are_checked_when_saved(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    create!(Form::factory() { slug: "taken" }).await?;

    app.post("/admin/forms")
        .acting_as(&manager)
        .json(json!({
            "name": "Bad",
            "slug": "taken",
            "fields": [
                { "label": "", "kind": "text" },
                { "label": "Pick", "kind": "choice", "options": [] },
                { "label": "What", "kind": "password" }
            ],
            "success_message": "Thanks",
            "notify": "not-an-address"
        }))
        .await
        .assert_invalid(&["slug"]);

    app.post("/admin/forms")
        .acting_as(&manager)
        .json(json!({
            "name": "Bad",
            "slug": "bad",
            "fields": [
                { "label": "", "kind": "text" },
                { "label": "Pick", "kind": "choice", "options": [] },
                { "label": "What", "kind": "password" }
            ],
            "success_message": "Thanks",
            "notify": "not-an-address"
        }))
        .await
        .assert_invalid(&["fields.0.label", "fields.1.options", "fields.2.kind", "notify"]);

    app.post("/admin/forms")
        .acting_as(&manager)
        .json(json!({ "name": "Empty", "slug": "empty", "fields": [], "success_message": "Thanks" }))
        .await
        .assert_invalid(&["fields"]);

    assert_eq!(Form::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn forms_3_only_staff_with_the_permission_manage_forms(app: Application) -> laravel::Result<()> {
    // Staff, but without `forms.manage` until a role grants it.
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;
    let admin = User::factory().admin().with_two_factor().create().await?;
    let form = Form::factory().create().await?;

    app.get("/admin/forms").await.assert_redirect_to("/login");
    for user in [&editor, &customer] {
        app.get("/admin/forms").acting_as(user).await.assert_forbidden();
        app.post("/admin/forms").acting_as(user).json(quote_form()).await.assert_forbidden();
        app.delete(format!("/admin/forms/{}", form.id))
            .acting_as(user)
            .await
            .assert_forbidden();
    }
    app.get("/admin/forms")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/forms/Index")
        .equals("forms.data.0.slug", form.slug.as_str());

    Ok(())
}

#[laravel::test]
async fn forms_4_a_form_block_links_a_page_to_its_form(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() {
        slug: "contact-sales",
        body: "```form\nform: quote\ntext: Tell us <b>more</b>.\nbutton: Get a quote\n```\n\n```form\nform: \"><script>x</script>\n```",
    })
    .await?;

    app.get("/pages/contact-sales")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(r#"<div class="not-prose cms-block forms-block"><p class="forms-block-text">Tell us &lt;b&gt;more&lt;/b&gt;.</p><p class="forms-block-text"><a class="forms-button" href="/forms/quote" rel="noopener noreferrer nofollow">Get a quote</a></p></div>"#)
                && !html.contains("<script")
        });

    Ok(())
}

#[laravel::test]
async fn forms_5_submissions_are_kept_and_emailed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let form = quote(&app).await?;

    app.get("/forms/quote")
        .await
        .assert_inertia()
        .component("forms/Show")
        .equals("form.fields.0.key", "your_name")
        .has("honeypot.token");
    app.get("/forms/missing").await.assert_not_found();

    app.post("/forms/quote/submissions")
        .header("referer", "http://localhost/pages/contact-sales")
        .json(json!({
            "values": { "your_name": "Ada", "email": "ADA@example.com", "budget": "Large", "seats": "12", "newsletter": true },
            "website": "",
            "form_token": form_token(),
        }))
        .await
        .assert_redirect();

    let message = ContactMessage::query().first().await?.expect("the submission was kept");
    assert_eq!(message.form.as_deref(), Some("Quote request"));
    assert_eq!(message.email, "ada@example.com");
    let fields: serde_json::Value = serde_json::from_str(message.fields.as_deref().unwrap())?;
    assert_eq!(fields[0], json!({ "label": "Your name", "value": "Ada" }));
    assert_eq!(fields[4], json!({ "label": "Newsletter", "value": "Yes" }));

    for address in form.notify_addresses() {
        mail.assert_queued_where::<ContactMessageEmail>(|queued| {
            queued.has_to(&address) && queued.text().is_some_and(|text| text.contains("Budget: Large"))
        });
    }

    Ok(())
}

#[laravel::test]
async fn forms_6_answers_are_checked_against_the_fields(app: Application) -> laravel::Result<()> {
    quote(&app).await?;

    app.post("/forms/quote/submissions")
        .json(json!({
            "values": { "your_name": "", "email": "nope", "budget": "Huge", "seats": "many", "details": "x".repeat(5001) },
            "form_token": form_token(),
        }))
        .await
        .assert_invalid(&[
            "values.your_name",
            "values.email",
            "values.budget",
            "values.seats",
            "values.details",
        ]);

    assert_eq!(ContactMessage::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn forms_7_bots_are_turned_away(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    quote(&app).await?;
    let answers = json!({ "your_name": "Bot", "email": "bot@example.com" });

    app.post("/forms/quote/submissions")
        .json(json!({ "values": answers, honeypot::FIELD: "http://spam.example", "form_token": form_token() }))
        .await
        .assert_invalid(&["form_token"]);
    app.post("/forms/quote/submissions")
        .json(json!({ "values": answers, "form_token": honeypot::issue()?.token }))
        .await
        .assert_invalid(&["form_token"]);

    assert_eq!(ContactMessage::query().count().await?, 0);
    mail.assert_nothing_sent();

    Ok(())
}

fn app_with_turnstile() -> Application {
    app::testing::configure()
        .with_env("TURNSTILE_SITE_KEY", "site-key")
        .with_env("TURNSTILE_SECRET_KEY", "secret-key")
        .create()
}

/// With Turnstile set up, forms need its check like the contact form does.
#[laravel::test(app = app_with_turnstile)]
async fn forms_7_turnstile_checks_submissions_when_configured(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "challenges.cloudflare.com/turnstile/v0/siteverify",
        |request: &client::Request| json!({ "success": request.data()["response"] == "good-token" }),
    );
    quote(&app).await?;
    app.get("/forms/quote").await.assert_inertia().equals("turnstile", "site-key");

    let submission = |captcha: &str| {
        json!({
            "values": { "your_name": "Ada", "email": "ada@example.com" },
            "form_token": form_token(),
            "captcha": captcha,
        })
    };
    app.post("/forms/quote/submissions").json(submission("bad-token")).await.assert_invalid(&["captcha"]);
    assert_eq!(ContactMessage::query().count().await?, 0);
    app.post("/forms/quote/submissions").json(submission("good-token")).await.assert_redirect();
    assert_eq!(ContactMessage::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn forms_8_the_inbox_shows_which_form_and_the_answers(app: Application) -> laravel::Result<()> {
    quote(&app).await?;
    app.post("/forms/quote/submissions")
        .json(json!({ "values": { "your_name": "Ada", "email": "ada@example.com" }, "form_token": form_token() }))
        .await
        .assert_redirect();
    let message = ContactMessage::query().first().await?.expect("kept");
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin/messages")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("inbox.data.0.form", "Quote request");
    app.get(format!("/admin/messages/{}", message.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("message.form", "Quote request")
        .satisfies("message.fields", |fields: String| fields.contains(r#""label":"Email","value":"ada@example.com""#));

    Ok(())
}

#[laravel::test(app = forms_off)]
async fn forms_9_the_module_can_be_switched_off(app: Application) {
    app.get("/forms/quote").await.assert_not_found();
    app.get("/admin/forms").await.assert_not_found();
}

fn forms_off() -> Application {
    with_module("forms", false).create()
}

/// Forms take forms.manage; their submissions are the inbox's, so they take contact.read.
#[laravel::test]
async fn forms_tools_list_forms_and_their_submissions(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let form = quote(&app).await?;
    create!(ContactMessage::factory() { form: Some(form.name.clone()), fields: Some(r#"[{"label":"Email","value":"ada@example.com"}]"#.to_owned()) }).await?;
    ContactMessage::factory().create().await?;

    let manager = manager().await?;
    let forms = app::tools::call(&manager, &config, false, "forms_list", json!({})).await.unwrap();
    assert_eq!(forms["items"][0]["slug"], "quote");
    assert_eq!(forms["items"][0]["fields"][0]["key"], "your_name");
    assert!(
        app::tools::call(&manager, &config, false, "forms_submissions", json!({ "slug": "quote" }))
            .await
            .is_err(),
        "submissions take contact.read"
    );

    let reader = staff_with(&["admin.access", "contact.read"]).await?;
    assert!(app::tools::call(&reader, &config, false, "forms_list", json!({})).await.is_err());
    let sent = app::tools::call(&reader, &config, false, "forms_submissions", json!({ "slug": "quote" }))
        .await
        .unwrap();
    assert_eq!(sent["total"], 1);
    assert_eq!(sent["items"][0]["fields"][0]["value"], "ada@example.com");

    Ok(())
}

#[laravel::test]
async fn forms_9_each_site_has_its_own_forms_and_inbox(app: Application) -> laravel::Result<()> {
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    let staff = manager().await?;
    let main_form = quote(&app).await?;

    // The same slug on another site is another form.
    app.post("/admin/forms")
        .acting_as(&staff)
        .with_session(json!({ "admin_site": shop.id }))
        .json(quote_form())
        .await
        .assert_redirect_to("/admin/forms");
    let shop_form = Form::query().filter(Form::site_id.eq(shop.id)).first().await?.expect("the shop's form");
    assert_ne!(shop_form.id, main_form.id);

    app.post("/forms/quote/submissions")
        .header("host", "shop.test")
        .json(json!({
            "values": { "your_name": "Ada", "email": "ada@example.com" },
            "website": "",
            "form_token": form_token(),
        }))
        .await
        .assert_redirect();
    let message = ContactMessage::query().first().await?.expect("the submission was kept");
    assert_eq!(message.site_id, shop.id);

    // The main site's admin sees neither the shop's form nor its message.
    app.get(format!("/admin/forms/{}/edit", shop_form.id))
        .acting_as(&staff)
        .await
        .assert_not_found();
    let inbox = staff_with(&["admin.access", "contact.read"]).await?;
    app.get(format!("/admin/messages/{}", message.id))
        .acting_as(&inbox)
        .await
        .assert_not_found();
    app.get(format!("/admin/messages/{}", message.id))
        .acting_as(&inbox)
        .with_session(json!({ "admin_site": shop.id }))
        .await
        .assert_ok();

    Ok(())
}

/// A submission is announced for plugins, the sender as a person and the answers without the
/// email ones.
#[laravel::test]
async fn forms_submissions_are_announced_for_plugins(app: Application) -> laravel::Result<()> {
    quote(&app).await?;
    let events = laravel::event::fake();
    app.post("/forms/quote/submissions")
        .json(json!({
            "values": { "your_name": "Ada", "email": "ADA@example.com", "budget": "Large" },
            "website": "",
            "form_token": form_token(),
        }))
        .await
        .assert_redirect();
    events.assert_dispatched_where::<app::events::Announced>(|event| {
        event.name == "form.submitted"
            && event.data["form"] == "quote"
            && event.data["answers"][0]["value"] == "Ada"
            && !event.data.to_string().to_lowercase().contains("ada@example.com")
            && event.people == [("sender", app::events::Person::Address("ada@example.com".into()))]
    });
    Ok(())
}

/// What the admin form sends for a field just added: an empty key and help, options as text.
#[laravel::test]
async fn forms_2_a_new_field_from_the_admin_form_saves(app: Application) -> laravel::Result<()> {
    app.post("/admin/forms")
        .acting_as(&manager().await?)
        .json(json!({
            "name": "Quote request",
            "slug": "quote-request",
            "fields": [{ "key": "", "label": "Your budget", "kind": "text", "required": false, "help": null, "options": [] }],
            "success_message": "Thanks.",
            "notify": ""
        }))
        .await
        .assert_redirect();

    let form = Form::first_where(Form::slug.eq("quote-request")).await?.expect("it was saved");
    assert_eq!(form.questions()[0].key, "your_budget");

    Ok(())
}

/// A form that asks for no email address still reaches staff: their email just has no one to reply to.
#[laravel::test]
async fn forms_without_an_email_field_are_still_emailed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.post("/admin/forms")
        .acting_as(&manager().await?)
        .json(json!({
            "name": "Feedback",
            "slug": "feedback",
            "fields": [{ "label": "Your thoughts", "kind": "longText", "required": true }],
            "success_message": "Thanks.",
            "notify": "sales@acme.test"
        }))
        .await
        .assert_redirect_to("/admin/forms");

    app.post("/forms/feedback/submissions")
        .json(json!({ "values": { "your_thoughts": "Lovely site." }, "website": "", "form_token": form_token() }))
        .await
        .assert_redirect();

    mail.assert_queued_where::<ContactMessageEmail>(|queued| {
        queued.has_to("sales@acme.test") && queued.reply_to().is_empty()
    });

    Ok(())
}
