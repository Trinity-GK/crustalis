//! Webhooks (Settings permission): addresses told about every content change. See
//! `delivery` for the payload and the signature, and the kernel's `support::public_urls` for the SSRF guard.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::Webhook;
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::public_urls::PublicHttpsUrl;

#[laravel::input]
#[validate(authenticated)]
pub struct WebhookInput {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(bail, required, max_length(2048), PublicHttpsUrl)]
    address: String,
    #[serde(default = "enabled")]
    active: bool,
    /// Replace the signing secret (the receiver must be given the new one).
    #[serde(default)]
    new_secret: bool,
}

fn enabled() -> bool {
    true
}

pub async fn index() -> laravel::Result<Page> {
    let webhooks = Webhook::on_site().order_by(Webhook::id).get().await?;

    Ok(inertia::render("admin/webhooks/Index", props! { webhooks }))
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/webhooks/Form",
        props! { "webhook" => None::<Webhook>, "secret" => None::<String> },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<WebhookInput>,
) -> laravel::Result<Redirect> {
    let webhook = create!(Webhook {
        name: input.name.trim(),
        url: input.address.trim(),
        secret: Webhook::new_secret(),
        active: input.active,
    })
    .await?;

    Entry::new("webhook.created", format!("Added webhook “{}”", webhook.name))
        .by(user.id)
        .on("webhook", webhook.id)
        .record()
        .await;

    inertia::flash("toast", "Webhook added. Give its secret to the receiver.")?;

    Ok(redirect!(edit, &webhook))
}

pub async fn edit(webhook: Webhook) -> laravel::Result<Page> {
    let secret = webhook.secret.to_string();

    Ok(inertia::render("admin/webhooks/Form", props! { webhook, secret }))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut webhook: Webhook,
    Form(input): Form<WebhookInput>,
) -> laravel::Result<Redirect> {
    let secret = match input.new_secret {
        true => Webhook::new_secret(),
        false => webhook.secret.to_string(),
    };

    update!(webhook {
        name: input.name.trim(),
        url: input.address.trim(),
        active: input.active,
        secret: secret,
    })
    .await?;

    Entry::new("webhook.updated", format!("Changed webhook “{}”", webhook.name))
        .by(user.id)
        .on("webhook", webhook.id)
        .record()
        .await;

    inertia::flash("toast", "Webhook saved.")?;

    Ok(redirect!(edit, &webhook))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, webhook: Webhook) -> laravel::Result<Redirect> {
    let (id, name) = (webhook.id, webhook.name.clone());
    webhook.delete().await?;

    Entry::new("webhook.deleted", format!("Removed webhook “{name}”"))
        .by(user.id)
        .on("webhook", id)
        .record()
        .await;

    inertia::flash("toast", "Webhook removed.")?;

    Ok(redirect!(index))
}
