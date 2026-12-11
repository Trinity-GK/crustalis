//! Email templates written in MJML, compiled on the server with `mrml`: a version per save and
//! language, a live preview, the site's email style (`{{ style.* }}`), and the one path template
//! email is sent through (`sending::send`), logged and kept within the site's rate. Staff with
//! `email.templates` edit them under Admin → Email; the style and sender are settings.
//! See docs/features/email.md. Off with `EMAIL_ENABLED=false`, removed with
//! `npm run module:remove email`.

pub mod admin;
pub mod mjml;
pub mod models;
pub mod sending;
pub mod starters;
pub mod style;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::{Module, Setting};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Email = Email;

pub struct Email;

/// Writing and testing templates under Admin → Email; grant it in Admin → Roles.
pub const TEMPLATES: Permission = Permission::Module("email.templates");

const SHAPES: &[(&str, &str)] = &[("rounded", "Rounded"), ("square", "Square"), ("pill", "Pill")];

/// The sender and the email style, per site, under Admin → Settings → Email.
const SETTINGS: &[Setting] = &[
    Setting::text("from_name", "Sender name").help("Empty uses the name in the site's mail settings."),
    Setting::text("from_address", "Sender address").help("Empty uses the address in the site's mail settings."),
    Setting::text("reply_to", "Reply-to address"),
    Setting::choice("look", "Starter look", starters::LOOKS)
        .help("The look of the templates a site starts with. Changing it later doesn't change saved templates."),
    Setting::text("logo", "Logo").help(
        "An https:// address, or a path on the site such as /media/logo.png. Templates use it as {{ style.logo }}.",
    ),
    Setting::choice("font", "Font", style::FONTS),
    Setting::text("background", "Background colour").default("#f4f4f5"),
    Setting::text("body", "Content background colour").default("#ffffff"),
    Setting::text("text", "Text colour").default("#18181b"),
    Setting::text("link", "Link colour").default("#2563eb"),
    Setting::text("button", "Button colour").default("#18181b"),
    Setting::text("button_text", "Button text colour").default("#ffffff"),
    Setting::choice("button_shape", "Button shape", SHAPES),
    Setting::number("width", "Content width in pixels", 480, 760, "600"),
    Setting::long_text("footer", "Footer text"),
    Setting::long_text("postal_address", "Postal address")
        .help("Shown in marketing email. Laws such as CAN-SPAM require one."),
];

#[derive(Debug, Clone, Section)]
pub struct EmailConfig {
    /// Whether Admin → Email is served and template email is sent.
    #[env("EMAIL_ENABLED", default = true)]
    pub enabled: bool,
    /// Emails sent per minute for each site, by everything that sends through this module.
    #[env("EMAIL_PER_MINUTE", default = 60)]
    pub per_minute: u32,
}

impl Module for Email {
    fn name(&self) -> &'static str {
        "email"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<EmailConfig>().enabled
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        use cms_kernel::support::sites::Scoped;
        &[Scoped::Site("template", "email_templates")]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            route
                .prefix("/admin/email")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(TEMPLATES),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::templates::index);
                    route.get("/templates/create", admin::templates::create);
                    route
                        .post("/templates", admin::templates::store)
                        .middleware(precognitive);
                    route.get("/templates/{template}/edit", admin::templates::edit);
                    route
                        .put("/templates/{template}", admin::templates::update)
                        .middleware(precognitive);
                    route.delete("/templates/{template}", admin::templates::destroy);
                    route.post("/templates/{template}/restorations", admin::restorations::store);
                    route
                        .post("/templates/{template}/tests", admin::test_sends::store)
                        .middleware(Throttle::per_minute(10).bucket("email-tests"));
                    route
                        .post("/previews", admin::previews::store)
                        .middleware(Throttle::per_minute(120).bucket("email-previews"));

                    // `npm run make:resource -- … --module=email` adds admin routes above this line.
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(TEMPLATES, "Edit email templates")]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<EmailConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

/// Good enough to catch typos; the mailer has the final say.
pub fn is_email(address: &str) -> bool {
    let Some((local, domain)) = address.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !address.contains(char::is_whitespace)
        && !address.contains(['<', '>', ',', '"'])
        && address.len() <= 255
}
