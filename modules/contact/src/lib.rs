//! The contact form (docs/content.md#contact-form): `/contact` on the site, its messages under
//! Admin → Messages for staff with `contact.read`, and an email to Settings → Contact email. The
//! forms module keeps its submissions here too. Off with `CONTACT_ENABLED=false`, removed with
//! `npm run module:remove contact` (after the forms module, which requires it).

pub mod admin;
pub mod exports;
pub mod mail;
pub mod models;
pub mod site;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::exports::Export;
use cms_kernel::modules::{
    AccountHooks, Extensions, Module, PublicPage, PublicPagesFuture, SectionFuture, SeedHooks, Task,
};
use cms_kernel::support::i18n::{self, Bundle};

use crate::models::ContactMessage;

pub static MODULE: Contact = Contact;

pub struct Contact;

/// Staff need this for Admin → Messages. It was `messages.read` in the core; a migration renamed it
/// in every role, so grants carry over.
pub const READ: Permission = Permission::Module("contact.read");

/// A message arrived in the inbox, from the contact form or a form builder form. The addresses in
/// the site's settings (or the form's) are emailed anyway, so staff get it in the app by default.
pub const NEW_MESSAGE: &str = "contact.message";

const NOTICES: &[cms_kernel::notices::Kind] =
    &[
        cms_kernel::notices::Kind::new(NEW_MESSAGE, "A new message in the inbox")
            .defaults(&[cms_kernel::notices::Channel::InApp]),
    ];

/// Tells staff who read the inbox about `message`.
pub async fn notify(message: &ContactMessage) {
    use cms_kernel::notices::{self, Audience, Notice};

    notices::send(
        Notice::new(NEW_MESSAGE, Audience::Permission(READ), "New message from :name")
            .with("name", &message.name)
            .link(format!("/admin/messages/{}", message.id)),
    )
    .await;
}

#[derive(Debug, Clone, Section)]
pub struct ContactConfig {
    /// Whether `/contact` and Admin → Messages are served.
    #[env("CONTACT_ENABLED", default = true)]
    pub enabled: bool,
}

pub fn enabled() -> bool {
    laravel::config().section::<ContactConfig>().enabled
}

impl Module for Contact {
    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        use cms_kernel::support::sites::Scoped;
        &[Scoped::Site("contact_message", "contact_messages")]
    }

    fn name(&self) -> &'static str {
        "contact"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
    }

    fn notices(&self) -> &'static [cms_kernel::notices::Kind] {
        NOTICES
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ContactConfig>().enabled
    }

    /// Messages visitors send, for staff.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["contact_messages"]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn public_pages(&self) -> PublicPagesFuture<'_> {
        Box::pin(async { Ok(vec![PublicPage::new("/contact", i18n::trans("Contact"), "Contact")]) })
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/contact", site::create);
            route
                .post("/contact", site::store)
                .middleware((precognitive, Throttle::per_minute(5).bucket("contact")));
        }
        if role.serves_admin() {
            route
                .prefix("/admin/messages")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(READ),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.get("/{contact_message}", admin::show);
                    route.delete("/{contact_message}", admin::destroy);
                });
        }
    }

    fn exports(&self) -> &'static [Export] {
        &[Export {
            key: "inbox",
            label: "Inbox",
            permission: READ,
            table: |request, _user| Box::pin(exports::table(request)),
        }]
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(READ, "Read contact form messages")]
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }
}

impl AccountHooks for Contact {
    /// The messages sent from their address.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let messages = sent_by(user).await?;
            if messages.is_empty() {
                return Ok(None);
            }
            Ok(Some(json!(
                messages
                    .iter()
                    .map(|message| json!({
                        "name": message.name,
                        "email": message.email,
                        "message": message.message,
                        "created_at": message.created_at,
                    }))
                    .collect::<Vec<_>>()
            )))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            if let Some(email) = user.verified_email() {
                ContactMessage::query()
                    .filter(ContactMessage::email.eq(email))
                    .delete()
                    .await?;
            }
            Ok(())
        })
    }
}

impl SeedHooks for Contact {
    /// A few messages in the inbox, some already read.
    fn showcase(&self) -> Task<'_> {
        Box::pin(async move {
            let messages = [
                ("Sofia Rossi", "en", "Do you build sites in Italian too?", true),
                ("山田 花子", "ja", "見積もりをお願いできますか。", false),
                (
                    "Ali Hassan",
                    "en",
                    "Our launch is in March. Is there time to start now?",
                    false,
                ),
                ("Emma Brown", "en", "Loved the post about approvals.", true),
            ];
            for (name, locale, message, read) in messages {
                let email = format!("{}@example.test", name.to_lowercase().replace(' ', "."));
                laravel::model::create!(ContactMessage {
                    name,
                    email: email.as_str(),
                    message,
                    locale,
                    read_at: read.then(laravel::now),
                })
                .await?;
            }
            Ok(())
        })
    }
}

/// Messages from the account's address, once it's confirmed (see `User::verified_email`).
async fn sent_by(user: &User) -> laravel::Result<Vec<ContactMessage>> {
    match user.verified_email() {
        Some(email) => {
            ContactMessage::query()
                .filter(ContactMessage::email.eq(email))
                .get()
                .await
        }
        None => Ok(Vec::new()),
    }
}
