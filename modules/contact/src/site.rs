//! The site's contact form at `/contact`: messages are kept for the admin inbox and emailed to the
//! contact address in Settings. Bots are kept out by the honeypot and a per-visitor rate limit.

use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::mail::ContactMessageEmail;
use crate::models::ContactMessage;
use cms_kernel::events::{self, Person};
use cms_kernel::http::precognition::Form;
use cms_kernel::support::i18n::{self};
use cms_kernel::support::{honeypot, seo, settings, turnstile};

#[laravel::input]
#[validate(anyone)]
pub struct NewContactMessage {
    #[validate(required, max_length(120))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(required, min_length(10), max_length(5000))]
    message: String,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
    #[serde(default)]
    captcha: Option<String>,
}

pub async fn create() -> laravel::Result<Page> {
    seo::describe(&i18n::trans("Contact"), None).await?;

    Ok(inertia::render(
        "Contact",
        props! {
            "honeypot" => honeypot::issue()?,
            "turnstile" => turnstile::site_key(),
        },
    ))
}

pub async fn store(Form(input): Form<NewContactMessage>) -> laravel::Result<Redirect> {
    // Not on a field: live validation of that field would clear it again a moment later.
    if !honeypot::passes(input.website.as_deref(), input.form_token.as_deref()) {
        invalid!(form_token => "We couldn't send your message. Please reload the page and try again.");
    }

    if !turnstile::passes(input.captcha.as_deref()).await {
        invalid!(captcha => "Please complete the check that you're not a robot.");
    }

    let message = create!(ContactMessage {
        name: input.name.trim(),
        email: &input.email,
        message: input.message.trim(),
        locale: i18n::current(),
    })
    .await?;
    crate::notify(&message).await;
    // For plugins that answer people who wrote in; they get a person token, never the address.
    events::announce(
        "contact.received",
        json!({ "id": message.id, "name": message.name, "locale": message.locale }),
        vec![("sender", Person::Address(message.email.clone()))],
    )
    .await;

    let site = settings::current().await?;
    if !site.contact_email.is_empty() {
        let admin_url = laravel::config()
            .section::<cms_kernel::config::cms::Cms>()
            .admin_url
            .clone()
            .unwrap_or_default();

        mail::to(site.contact_email.as_str())
            .queue(ContactMessageEmail {
                inbox_url: format!("{}/admin/messages/{}", admin_url.trim_end_matches('/'), message.id),
                site_name: site.site_name.clone(),
                locale: cms_kernel::support::i18n::locales().content_default(),
                message,
            })
            .await?;
    }

    inertia::flash("toast", "Thank you! Your message was sent.")?;

    // Back to wherever the form was: `/contact`, or a module's own window onto the same endpoint.
    Ok(Redirect::back())
}
