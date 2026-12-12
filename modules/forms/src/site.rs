//! A form on the site at `/forms/<slug>`, and what happens when someone sends it: the answers are
//! checked against the form's fields, kept in the admin inbox and emailed to the form's addresses.
//! Bots are kept out by the honeypot and a per-visitor rate limit, as on the contact form.

use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde_json::{Map, Value, json};

use crate::admin::is_email;
use crate::models::{FieldKind, Form, FormField};
use cms_kernel::events::{self, Person};
use cms_kernel::support::i18n::{self};
use cms_kernel::support::{honeypot, seo, settings, turnstile};
use cms_module_contact::mail::ContactMessageEmail;
use cms_module_contact::models::ContactMessage;

#[laravel::input]
#[validate(anyone)]
pub struct Submission {
    /// The answers, by field key.
    #[serde(default)]
    values: Map<String, Value>,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
    /// The Turnstile response, when keys are configured (as on the contact form).
    #[serde(default)]
    captcha: Option<String>,
}

pub async fn show(Params(slug): Params<String>) -> laravel::Result<Page> {
    let form = find(&slug).await?;
    seo::describe(&form.name, None).await?;

    Ok(inertia::render(
        "forms/Show",
        props! {
            "form" => json!({
                "name": form.name,
                "slug": form.slug,
                "fields": form.questions(),
                "successMessage": form.success_message,
            }),
            "honeypot" => honeypot::issue()?,
            "turnstile" => turnstile::site_key(),
        },
    ))
}

pub async fn store(Params(slug): Params<String>, Valid(input): Valid<Submission>) -> laravel::Result<Redirect> {
    let form = find(&slug).await?;

    if !honeypot::passes(input.website.as_deref(), input.form_token.as_deref()) {
        invalid!(form_token => "We couldn't send your message. Please reload the page and try again.");
    }
    if !turnstile::passes(input.captcha.as_deref()).await {
        invalid!(captcha => "Please complete the check that you're not a robot.");
    }

    let questions = form.questions();
    let answers = answers(&questions, &input.values)?;
    let email = answers
        .iter()
        .find(|(field, value)| field.kind == FieldKind::Email && !value.is_empty())
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let summary: String = answers
        .iter()
        .map(|(field, value)| format!("{}: {}\n", field.label, value))
        .collect();
    let fields: Vec<Value> = answers
        .iter()
        .map(|(field, value)| json!({ "label": field.label, "value": value }))
        .collect();

    let message = create!(ContactMessage {
        name: form.name.as_str(),
        email: &email,
        message: summary.trim_end(),
        locale: i18n::current(),
        form: Some(form.name.clone()),
        fields: Some(serde_json::to_string(&fields)?),
    })
    .await?;
    cms_module_contact::notify(&message).await;
    // The answers go to plugins without the email ones: the sender is a person token instead.
    let answers: Vec<Value> = answers
        .iter()
        .filter(|(field, _)| field.kind != FieldKind::Email)
        .map(|(field, value)| json!({ "key": field.key, "label": field.label, "value": value }))
        .collect();
    let sender = (!email.is_empty()).then(|| ("sender", Person::Address(email.clone())));
    events::announce(
        "form.submitted",
        json!({ "form": form.slug, "id": message.id, "answers": answers, "locale": message.locale }),
        sender.into_iter().collect(),
    )
    .await;

    let recipients = form.notify_addresses();
    if !recipients.is_empty() {
        let site = settings::current().await?;
        let admin_url = laravel::config()
            .section::<cms_kernel::config::cms::Cms>()
            .admin_url
            .clone()
            .unwrap_or_default();
        for recipient in recipients {
            mail::to(recipient.as_str())
                .queue(ContactMessageEmail {
                    inbox_url: format!("{}/admin/messages/{}", admin_url.trim_end_matches('/'), message.id),
                    site_name: site.site_name.clone(),
                    locale: cms_kernel::support::i18n::locales().content_default(),
                    message: message.clone(),
                })
                .await?;
        }
    }

    inertia::flash("toast", form.success_message.as_str())?;

    Ok(Redirect::back())
}

async fn find(slug: &str) -> laravel::Result<Form> {
    match Form::on_site().filter(Form::slug.eq(slug)).first().await? {
        Some(form) => Ok(form),
        None => laravel::abort!(404),
    }
}

/// Each field with what was sent for it, as text, or the errors keyed `values.<key>`.
fn answers<'a>(fields: &'a [FormField], sent: &Map<String, Value>) -> laravel::Result<Vec<(&'a FormField, String)>> {
    let mut answers = Vec::with_capacity(fields.len());
    let mut errors = InvalidInput::new();

    for field in fields {
        let key = format!("values.{}", field.key);
        let value = sent.get(&field.key).unwrap_or(&Value::Null);
        match answer(field, value) {
            Ok(text) if text.is_empty() && field.required => {
                errors.add(key, "This field is required.");
            }
            Ok(text) => answers.push((field, text)),
            Err(message) => {
                errors.add(key, message);
            }
        }
    }

    match errors.is_empty() {
        true => Ok(answers),
        false => Err(errors.into()),
    }
}

/// The answer as text (empty when there is none), or what's wrong with it.
fn answer(field: &FormField, value: &Value) -> Result<String, &'static str> {
    let text = match value {
        Value::Null => String::new(),
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        Value::Bool(checked) if field.kind == FieldKind::Checkbox => {
            return Ok(if *checked { "Yes".to_owned() } else { String::new() });
        }
        _ => return Err("This answer isn't valid."),
    };
    if text.is_empty() {
        return Ok(text);
    }

    match field.kind {
        FieldKind::Text if text.chars().count() > 255 => Err("Keep this to 255 characters."),
        FieldKind::LongText if text.chars().count() > 5000 => Err("Keep this to 5,000 characters."),
        FieldKind::Email if !is_email(&text) => Err("Enter a valid email address."),
        FieldKind::Number if text.parse::<f64>().map_or(true, |n| !n.is_finite()) || text.len() > 30 => {
            Err("Enter a number.")
        }
        FieldKind::Choice if !field.options.contains(&text) => Err("Choose one of the options."),
        FieldKind::Checkbox if !matches!(text.as_str(), "1" | "true" | "on") => Err("This answer isn't valid."),
        FieldKind::Checkbox => Ok("Yes".to_owned()),
        FieldKind::Email => Ok(text.to_lowercase()),
        _ => Ok(text),
    }
}
