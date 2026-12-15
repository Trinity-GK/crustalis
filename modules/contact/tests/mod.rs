//! The contact form: messages are kept for the inbox, emailed to the contact address, and bots are
//! turned away.

use app::models::User;
use app::modules::contact::mail::ContactMessageEmail;
use app::modules::contact::models::ContactMessage;
use app::support::honeypot;
use laravel::http::client;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

/// A token issued long enough ago to pass the timing check.
fn form_token() -> String {
    let issued = laravel::now().timestamp().as_second() - 10;
    laravel::crypt::encrypt_string(&issued.to_string()).unwrap()
}

fn message(text: &str) -> serde_json::Value {
    json!({ "name": "Ada", "email": "ADA@example.com", "message": text, "website": "", "form_token": form_token() })
}

async fn set_contact_email(app: &Application, email: &str) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    app.put("/admin/settings")
        .acting_as(&admin)
        .json(json!({ "site_name": "Acme", "contact_email": email }))
        .await
        .assert_redirect();
    Ok(())
}

#[laravel::test]
async fn contact_1_messages_are_kept_and_emailed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    set_contact_email(&app, "team@acme.test").await?;

    app.get("/contact")
        .await
        .assert_inertia()
        .component("Contact")
        .has("honeypot.token");

    app.post("/contact")
        .header("referer", "/contact")
        .json(message("Hello, I'd like a quote."))
        .await
        .assert_redirect_to("/contact");

    // A form elsewhere (like a module's contact window) is sent back to its own page.
    app.post("/contact")
        .header("referer", "/")
        .json(message("Hello from the home page."))
        .await
        .assert_redirect_to("/");

    let saved = ContactMessage::query().first().await?.expect("the message was kept");
    assert_eq!((saved.email.as_str(), saved.read_at), ("ada@example.com", None));

    mail.assert_queued_where::<ContactMessageEmail>(|queued| {
        queued.has_to("team@acme.test")
            && queued.subject() == "New message from Ada"
            && queued
                .text()
                .is_some_and(|text| text.contains("Hello, I'd like a quote."))
    });

    Ok(())
}

#[laravel::test]
async fn contact_1_without_a_contact_email_messages_wait_in_the_inbox(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.post("/contact")
        .json(message("Is anyone there?"))
        .await
        .assert_redirect();

    assert_eq!(ContactMessage::query().count().await?, 1);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn contact_2_bots_and_bad_input_are_turned_away(app: Application) -> laravel::Result<()> {
    // The hidden field filled in, or a token issued just now: a bot.
    let mut filled = message("Buy cheap things now!!");
    filled[honeypot::FIELD] = json!("http://spam.example");
    app.post("/contact").json(filled).await.assert_invalid(&["form_token"]);

    let mut instant = message("Buy cheap things now!!");
    instant["form_token"] = json!(honeypot::issue()?.token);
    app.post("/contact").json(instant).await.assert_invalid(&["form_token"]);

    app.post("/contact")
        .json(json!({ "name": "", "email": "nope", "message": "short", "form_token": form_token() }))
        .await
        .assert_invalid(&["name", "email", "message"]);

    assert_eq!(ContactMessage::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn contact_3_staff_with_messages_read_use_the_inbox(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    let message = ContactMessage::factory().create().await?;

    app.get("/admin/messages")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("unread", 1);
    app.get(format!("/admin/messages/{}", message.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("message.id", message.id);
    assert!(
        ContactMessage::find_or_fail(message.id).await?.read_at.is_some(),
        "opening marks it read"
    );
    app.get("/admin/messages")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("unread", 0);

    // Editors don't have messages.read unless a role grants it.
    app.get("/admin/messages").acting_as(&editor).await.assert_forbidden();

    app.delete(format!("/admin/messages/{}", message.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(ContactMessage::query().count().await?, 0);

    Ok(())
}

// The Turnstile check (CAPTCHA-1 to CAPTCHA-4) on the contact form.

fn app_with_turnstile() -> Application {
    app::testing::configure()
        .with_env("TURNSTILE_SITE_KEY", "site-key")
        .with_env("TURNSTILE_SECRET_KEY", "secret-key")
        .with_env("APP_DEBUG", "false")
        .create()
}

fn captcha_message(captcha: &str) -> serde_json::Value {
    json!({
        "name": "Ada",
        "email": "ada@example.com",
        "message": "Hello, I'd like a quote.",
        "website": "",
        "form_token": form_token(),
        "captcha": captcha,
    })
}

#[laravel::test]
async fn contact_captcha_1_off_without_keys(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    app.get("/contact")
        .await
        .assert_inertia()
        .component("Contact")
        .equals("turnstile", serde_json::Value::Null);
    app.post("/contact")
        .header("referer", "/contact")
        .json(captcha_message(""))
        .await
        .assert_redirect_to("/contact");

    assert_eq!(ContactMessage::query().count().await?, 1);
    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test(app = app_with_turnstile)]
async fn contact_captcha_2_forms_need_a_passing_check(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "challenges.cloudflare.com/turnstile/v0/siteverify",
        |request: &client::Request| match request.data()["response"].as_str() {
            Some("good-token") => json!({ "success": true }),
            _ => json!({ "success": false, "error-codes": ["invalid-input-response"] }),
        },
    );

    app.get("/contact")
        .await
        .assert_inertia()
        .equals("turnstile", "site-key");

    app.post("/contact")
        .header("referer", "/contact")
        .json(captcha_message(""))
        .await
        .assert_invalid(&["captcha"]);
    app.post("/contact")
        .json(captcha_message("bad-token"))
        .await
        .assert_invalid(&["captcha"]);
    assert_eq!(ContactMessage::query().count().await?, 0);

    app.post("/contact")
        .header("referer", "/contact")
        .json(captcha_message("good-token"))
        .await
        .assert_redirect_to("/contact");
    assert_eq!(ContactMessage::query().count().await?, 1);

    http.assert_sent(|request| request.data()["secret"] == "secret-key");
    Ok(())
}

#[laravel::test(app = app_with_turnstile)]
async fn contact_captcha_3_an_outage_turns_the_form_away(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("challenges.cloudflare.com/*", client::failed_connection());

    app.post("/contact")
        .header("referer", "/contact")
        .json(captcha_message("good-token"))
        .await
        .assert_invalid(&["captcha"]);
    assert_eq!(ContactMessage::query().count().await?, 0);
    Ok(())
}

#[laravel::test(app = app_with_turnstile)]
async fn contact_captcha_4_the_site_allows_the_turnstile_frame(app: Application) {
    app.get("/contact").await.assert_header_contains(
        "content-security-policy",
        "frame-src https://challenges.cloudflare.com;",
    );
}

/// GDPR-1 and GDPR-2 through the module's `personal_data` and `forget`.
#[cfg(module = "accounts")]
#[laravel::test]
async fn contact_messages_are_in_the_data_export_and_go_with_the_account(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com", password: "Correct-Horse-42" }).await?;
    create!(ContactMessage::factory() { email: "ada@example.com", message: "Hello there" }).await?;
    create!(ContactMessage::factory() { email: "bob@example.com" }).await?;

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(app::testing::sudo())
        .await;
    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    assert_eq!(data["modules"]["contact"][0]["message"], "Hello there");

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "Correct-Horse-42")])
        .await
        .assert_redirect_to("/");
    assert_eq!(ContactMessage::query().count().await?, 1, "only other people's messages stay");

    Ok(())
}

/// An admin deleting someone (an erasure request, say) deletes what modules keep too.
#[cfg(module = "accounts")]
#[laravel::test]
async fn contact_messages_go_when_an_admin_deletes_the_account(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let user = create!(User::factory() { email: "ada@example.com" }).await?;
    create!(ContactMessage::factory() { email: "ada@example.com" }).await?;

    app.delete(format!("/admin/users/{}", user.id))
        .acting_as(&admin)
        .with_session(app::testing::sudo())
        .await
        .assert_redirect();

    assert_eq!(ContactMessage::query().count().await?, 0);
    assert!(User::find(user.id).await?.is_none());

    Ok(())
}

/// Anyone can sign up with someone else's address: until it's confirmed, the messages sent from it
/// are neither shown to nor deleted with that account.
#[cfg(module = "accounts")]
#[laravel::test]
async fn contact_messages_need_a_confirmed_address(app: Application) -> laravel::Result<()> {
    let squatter =
        create!(User::factory().unverified() { email: "ada@example.com", password: "Correct-Horse-42" }).await?;
    create!(ContactMessage::factory() { email: "ada@example.com", message: "Hello there" }).await?;

    let response = app
        .get("/settings/account/export")
        .acting_as(&squatter)
        .with_session(app::testing::sudo())
        .await;
    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    assert!(data["modules"]["contact"].is_null());

    app.delete("/settings/account")
        .acting_as(&squatter)
        .form([("password", "Correct-Horse-42")])
        .await
        .assert_redirect_to("/");
    assert_eq!(ContactMessage::query().count().await?, 1, "Ada's message stays");

    Ok(())
}

fn switched_off() -> Application {
    app::testing::with_module("contact", false).create()
}

#[laravel::test(app = switched_off)]
async fn contact_switched_off_serves_nothing(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/contact").await.assert_not_found();
    app.get("/admin/messages").acting_as(&admin).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn contact_tools_read_the_inbox(_app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let message = ContactMessage::factory().create().await?;

    let editor = User::factory().editor().with_two_factor().create().await?;
    let refused = app::tools::call(&editor, &config, false, "contact_messages_list", json!({})).await;
    assert!(refused.is_err(), "it takes contact.read");

    let admin = User::factory().admin().with_two_factor().create().await?;
    let inbox = app::tools::call(&admin, &config, false, "contact_messages_list", json!({}))
        .await
        .unwrap();
    assert_eq!((inbox["total"].clone(), inbox["unread"].clone()), (json!(1), json!(1)));
    assert_eq!(inbox["items"][0]["id"], message.id);
    assert_eq!(inbox["items"][0]["form"], "Contact form");
    assert!(
        ContactMessage::find_or_fail(message.id).await?.read_at.is_none(),
        "reading the list doesn't mark messages read"
    );

    Ok(())
}

#[laravel::test]
async fn contact_the_inbox_shows_one_forms_submissions(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    create!(ContactMessage { name: "Ada", email: "ada@example.com", message: "Hi", locale: "en" }).await?;
    create!(ContactMessage {
        name: "Quote request",
        email: "bo@example.com",
        message: "Budget: 10",
        locale: "en",
        form: Some("Quote request".to_owned()),
    })
    .await?;

    app.get("/admin/messages?form=Quote%20request")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("inbox.data", 1)
        .equals("inbox.data.0.email", "bo@example.com")
        .equals("form", "Quote request");

    Ok(())
}

/// A name typed with a line break still reaches staff: the email's subject and reply name are kept
/// on one line, where mail would otherwise refuse to send it.
#[laravel::test]
async fn contact_a_name_with_a_line_break_is_still_emailed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    set_contact_email(&app, "team@acme.test").await?;

    let mut body = message("Hello, I'd like a quote.");
    body["name"] = json!("Ada\r\nBcc: someone@example.test");
    app.post("/contact").json(body).await.assert_redirect();

    mail.assert_queued_where::<ContactMessageEmail>(|queued| {
        queued.subject() == "New message from Ada Bcc: someone@example.test"
            && queued.reply_to().iter().all(|address| address.name().is_none_or(|name| !name.contains('\n')))
    });

    Ok(())
}
