//! Text messages (docs/features/sms.md): sends the texts other modules ask for
//! (`cms_kernel::support::texts`), such as booking reminders, within a monthly limit per site;
//! sends notices by text to staff who checked their number; and adds Twilio and Vonage beside the
//! framework's own sender. Not offered for signing in. Off with `SMS_ENABLED=false`, removed with
//! `npm run module:remove sms`.

pub mod admin;
pub mod listeners;
pub mod models;
pub mod providers;
pub mod sending;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{
    AccountHooks, Check, Extensions, Module, SectionFuture, SeedHooks, Setting, Task, TextFuture, TextHooks,
};
use cms_kernel::notices::{Channel, Kind};
use cms_kernel::support::i18n::Bundle;
use cms_kernel::support::texts::Text;

use crate::models::{Phone, TextMessage};
use crate::providers::Provider;

pub static MODULE: Sms = Sms;

pub struct Sms;

/// Staff need this to see the site's texts and their count under Admin → Text messages.
pub const MANAGE: Permission = Permission::Module("sms.manage");

const SETTINGS: &[Setting] = &[Setting::number("monthly_limit", "Texts a month", 0, 100_000, "100")
    .help("Each text costs money, so the site stops sending at this many a calendar month (UTC) and tells its admins. 0 sends none.")];

const NOTICES: &[Kind] = &[
    Kind::new(sending::LIMIT_REACHED, "Text messages stopped at the monthly limit")
        .defaults(&[Channel::InApp, Channel::Mail]),
];

#[derive(Debug, Clone, Section)]
pub struct SmsConfig {
    /// Whether texts are sent and the screens served.
    #[env("SMS_ENABLED", default = true)]
    pub enabled: bool,
    /// `laravel` (the framework's `SMS_SENDER`: Telnyx, or the log), `twilio` or `vonage`.
    #[env("SMS_PROVIDER", default = "laravel")]
    pub provider: String,
    #[env("TWILIO_ACCOUNT_SID", default = "")]
    pub twilio_account_sid: String,
    #[env("TWILIO_AUTH_TOKEN", default = "")]
    pub twilio_auth_token: String,
    #[env("VONAGE_API_KEY", default = "")]
    pub vonage_api_key: String,
    #[env("VONAGE_API_SECRET", default = "")]
    pub vonage_api_secret: String,
}

pub fn enabled() -> bool {
    laravel::config().section::<SmsConfig>().enabled
}

impl Module for Sms {
    fn name(&self) -> &'static str {
        "sms"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn TextHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<SmsConfig>().enabled
    }

    /// Messages sent, for the admin.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["sms_messages"]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if !role.serves_admin() {
            return;
        }
        route
            .prefix("/admin/sms")
            .middleware((
                Authenticate,
                require_permission(Permission::AdminAccess),
                require_verified_email,
                require_staff_two_factor,
            ))
            .group(|route| {
                route
                    .get("/", admin::messages::index)
                    .middleware(require_permission(MANAGE));
                route.get("/phone", admin::phone::show);
                route
                    .put("/phone", admin::phone::update)
                    .middleware(Throttle::per_minute(3).bucket("sms-phone"));
                route.delete("/phone", admin::phone::destroy);
                route
                    .post("/phone/verification", admin::phone_verification::store)
                    .middleware(Throttle::per_minute(10).bucket("sms-code"));
            });
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "See the site’s text messages")]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn notices(&self) -> &'static [Kind] {
        NOTICES
    }

    fn checks(&self, config: &Config) -> Vec<Check> {
        let sms = config.section::<SmsConfig>();
        let missing = match Provider::of(sms) {
            Provider::Laravel => return Vec::new(),
            Provider::Twilio => sms.twilio_account_sid.is_empty() || sms.twilio_auth_token.is_empty(),
            Provider::Vonage => sms.vonage_api_key.is_empty() || sms.vonage_api_secret.is_empty(),
        };
        let mut checks = Vec::new();
        if missing {
            checks.push(Check::error(format!(
                "SMS_PROVIDER is {} but its keys are empty: texts will fail",
                sms.provider
            )));
        }
        if config.sms.from.as_deref().unwrap_or_default().is_empty() {
            checks.push(Check::error(
                "SMS_FROM is empty: Twilio and Vonage need the number texts come from",
            ));
        }
        checks
    }

    /// The signed-in person's checked number, masked, for the notification settings.
    fn props_for<'a>(&'a self, bundle: Bundle, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            if bundle != Bundle::Admin {
                return Ok(None);
            }
            let phone = admin::phone::of(user)
                .await?
                .filter(|phone| phone.verified_at.is_some());
            Ok(Some(json!({ "phone": phone.map(|phone| phone.masked()) })))
        })
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }
}

impl AccountHooks for Sms {
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let phone = admin::phone::of(user).await?;
            let texts = TextMessage::query()
                .filter(TextMessage::user_id.eq(user.id))
                .count()
                .await?;
            if phone.is_none() && texts == 0 {
                return Ok(None);
            }
            Ok(Some(json!({
                "phone": phone.map(|phone| json!({
                    "number": phone.number,
                    "checked_at": phone.verified_at.map(|at| at.to_string()),
                })),
                "texts_sent_to_you": texts,
            })))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            Phone::query().filter(Phone::user_id.eq(user.id)).delete().await?;
            for mut message in TextMessage::query()
                .filter(TextMessage::user_id.eq(user.id))
                .get()
                .await?
            {
                laravel::model::update!(message { user_id: None::<u64> }).await?;
            }
            Ok(())
        })
    }
}

impl TextHooks for Sms {
    fn sends_texts(&self) -> bool {
        true
    }

    fn send_text<'a>(&'a self, text: &'a Text) -> TextFuture<'a> {
        Box::pin(async move { sending::send(text).await.map(Some) })
    }
}

impl SeedHooks for Sms {
    fn demo(&self) -> Task<'_> {
        Box::pin(demo())
    }
}

/// A few texts this month, so Admin → Text messages shows its list and count.
async fn demo() -> laravel::Result<()> {
    if TextMessage::on_site().count().await? > 0 {
        return Ok(());
    }
    for (purpose, ending) in [
        ("sms.check", "678"),
        ("bookings.reminder", "214"),
        ("sms.notice", "678"),
    ] {
        laravel::model::create!(TextMessage {
            purpose: purpose,
            ending: ending,
            status: models::SENT
        })
        .await?;
    }
    Ok(())
}
