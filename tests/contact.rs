//! The contact form: messages are kept for the inbox, emailed to the contact address, and bots are
//! turned away.

use app::mail::ContactMessageEmail;
use app::models::{ContactMessage, User};
use app::support::honeypot;
use laravel::mail;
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
        .header("referer", "http://localhost/contact")
        .json(message("Hello, I'd like a quote."))
        .await
        .assert_redirect_to("/contact");

    // A form elsewhere (like a module's contact window) is sent back to its own page.
    app.post("/contact")
        .header("referer", "http://localhost/")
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
