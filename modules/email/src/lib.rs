//! Email templates written in MJML, compiled on the server with `mrml`: a version per save and
//! language, a live preview, the site's email style (`{{ style.* }}`), and the one path template
//! email is sent through (`sending::send`), logged and kept within the site's rate. Staff with
//! `email.templates` edit them under Admin → Email; the style and sender are settings.
//!
//! Every send checks the site's suppression list, which unsubscribe links (`unsubscribe`), the mail
//! provider's bounce webhooks and the SMTP bounce mailbox (`bounces`, `mailbox`) fill. Staff with
//! `email.manage` see the sending log and the list, and set up bounce handling. Marketing email
//! is tracked as the site chooses (`tracking`): off, counts only (the default) or per person.
//! The kernel's account emails come out in the site's style, or as templates staff rewrite
//! (`account_mail`).
//! See docs/features/email.md. Off with `EMAIL_ENABLED=false`, removed with
//! `npm run module:remove email`.

pub mod account_mail;
pub mod admin;
pub mod bounces;
pub mod compiler;
pub mod mailbox;
pub mod mjml;
pub mod models;
pub mod sending;
pub mod starters;
pub mod style;
pub mod template_mail;
pub mod tools;
pub mod tracking;
pub mod unsubscribe;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::http::middleware::{LimitBody, PreventRequestForgery, Throttle};
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::http::middleware::{
    require_password, require_permission, require_permission_everywhere, require_staff_two_factor,
    require_verified_email,
};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::models::User;
use cms_kernel::modules::{
    AccountHooks, Card, DashboardHooks, Extensions, MailHooks, Module, SectionFuture, Setting, Task,
};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Email = Email;

pub struct Email;

/// Writing and testing templates under Admin → Email; grant it in Admin → Roles.
pub const TEMPLATES: Permission = Permission::Module("email.templates");
/// The sending log, the suppression list and bounce handling.
pub const MANAGE: Permission = Permission::Module("email.manage");

const OFFERS: &[(&str, &str)] = &[
    ("both", "“Only emails like this one” and “all marketing email”"),
    ("all", "Only “all marketing email”"),
];

const TRACKING: &[(&str, &str)] = &[
    (
        "counts",
        "Counts only: opens and clicks per email and link, nothing about who",
    ),
    ("person", "Per person: also who opened and clicked"),
    ("off", "Off"),
];

const SHAPES: &[(&str, &str)] = &[("rounded", "Rounded"), ("square", "Square"), ("pill", "Pill")];

/// The sender and the email style, per site, under Admin → Settings → Email.
const SETTINGS: &[Setting] = &[
    Setting::text("from_name", "Sender name").help("Empty uses the name in the site's mail settings."),
    Setting::text("from_address", "Sender address").help("Empty uses the address in the site's mail settings."),
    Setting::text("reply_to", "Reply-to address"),
    Setting::choice("look", "Starter look", starters::LOOKS)
        .help("The look of the templates a site starts with. Changing it later doesn't change saved templates."),
    Setting::choice("core_mail", "Account emails", account_mail::CHOICES).help(
        "Password reset, email confirmation and the other emails about accounts. Whatever the choice, if one can't be made the built-in one is sent, so no one is locked out.",
    ),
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
    Setting::choice("unsubscribe_offers", "Unsubscribe links offer", OFFERS).help(
        "For marketing email whose sender has no unsubscribe page of its own. One-click unsubscribing from the mail app stops the first.",
    ),
    Setting::number("soft_bounces", "Soft bounces before an address is suppressed", 1, 10, "3")
        .help("Counted over 30 days. A hard bounce or a spam complaint suppresses an address at once."),
    Setting::number("keep_days", "Days to keep the sending log", 7, 730, "90"),
    Setting::choice("tracking", "Open and click tracking", TRACKING).help(
        "For marketing email. Per person keeps who opened and clicked for as long as the sending log: mention it in the site's privacy policy before turning it on. Opens are an estimate, since many mail apps load images for everyone or for no one.",
    ),
    Setting::toggle("track_transactional", "Track transactional email too"),
    Setting::toggle("utm", "Add UTM tags to links to the site in new campaigns"),
    Setting::number("stop_bounces", "Pause a campaign when this many in 100 emails bounce", 1, 50, "5")
        .help("Checked once a campaign has sent 500 emails. Mail providers start to act at about 5."),
    Setting::number(
        "stop_complaints",
        "Pause a campaign when this many in 10,000 emails are marked as spam",
        1,
        500,
        "30",
    )
    .help("30 is 0.3%, the most Gmail and Yahoo accept from bulk senders."),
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

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn MailHooks>(self);
        extensions.add::<dyn DashboardHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<EmailConfig>().enabled
    }

    /// What was sent and what came back, for the admin.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["email_events", "email_link_counts", "email_sends", "email_suppressions"]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        use cms_kernel::support::sites::Scoped;
        &[
            Scoped::Site("template", "email_templates"),
            Scoped::Site("suppression", "email_suppressions"),
        ]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/email/unsubscribe/{token}", unsubscribe::show);
            // Mail apps send the one-click unsubscribe (RFC 8058) without a session or CSRF token;
            // the signed token in the address is what proves it came from the email.
            route
                .get("/email/o/{token}", tracking::open)
                .middleware(Throttle::per_minute(600).bucket("email-tracking"));
            route
                .get("/email/c/{token}", tracking::click)
                .middleware(Throttle::per_minute(600).bucket("email-tracking"));
            route
                .post("/email/unsubscribe/{token}", unsubscribe::store)
                .middleware(Throttle::per_minute(10).bucket("email-unsubscribe"))
                .without_middleware::<PreventRequestForgery>();
            // Providers sign their reports; there's no session to check.
            route
                .post("/email/webhooks/{provider}", bounces::store)
                .middleware((
                    Throttle::per_minute(300).bucket("email-webhooks"),
                    LimitBody::bytes(512 * 1024),
                ))
                .without_middleware::<PreventRequestForgery>();
        }
        if role.serves_admin() {
            route
                .prefix("/admin/email")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/sends", admin::sends::index);
                    route.get("/suppressions", admin::suppressions::index);
                    route.post("/suppressions", admin::suppressions::store);
                    route.delete("/suppressions/{suppression}", admin::suppressions::destroy);
                    route.get("/bounces", admin::bounces::edit).middleware(require_password);
                    // Shared by every site, with a mailbox password and the webhook secrets: the
                    // permission on every site, and the password.
                    route
                        .put("/bounces", admin::bounces::update)
                        .middleware((require_permission_everywhere(MANAGE), require_password));
                    route.get("/compiler", admin::compiler::edit);
                    route.put("/compiler", admin::compiler::update).middleware((
                        require_permission_everywhere(MANAGE),
                        Throttle::per_minute(10).bucket("email-compiler"),
                    ));
                });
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
        &[
            (TEMPLATES, "Edit email templates"),
            (MANAGE, "See the sending log, manage the suppression list and bounces"),
        ]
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

impl AccountHooks for Email {
    /// What the site sent them (from the log) and whether their address is suppressed. Matched by
    /// their account and their verified address, never an address they haven't proved is theirs.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let hash = user.verified_email().map(|email| sending::address_hash(&email));
            let mut sends = models::Send::query().filter(models::Send::user_id.eq(user.id));
            if let Some(hash) = &hash {
                sends = models::Send::query()
                    .filter(models::Send::user_id.eq(user.id) | models::Send::address_hash.eq(hash.as_str()));
            }
            let sends = sends.order_by(models::Send::id.asc()).get().await?;
            let events: Vec<_> = models::Event::query()
                .filter(models::Event::send_id.is_in(sends.iter().map(|send| send.id).collect::<Vec<_>>()))
                .order_by(models::Event::id.asc())
                .get()
                .await?
                .into_iter()
                .map(|event| {
                    json!({
                        "site_id": event.site_id,
                        "kind": event.kind,
                        "url": event.url,
                        "created_at": event.created_at,
                    })
                })
                .collect();
            let sends: Vec<_> = sends
                .into_iter()
                .map(|send| {
                    json!({
                        "site_id": send.site_id,
                        "source": send.source,
                        "kind": send.kind,
                        "status": send.status,
                        "template_id": send.template_id,
                        "created_at": send.created_at,
                    })
                })
                .collect();
            let suppressions: Vec<_> = match &hash {
                Some(hash) => models::Suppression::query()
                    .filter(models::Suppression::address_hash.eq(hash.as_str()))
                    .get()
                    .await?
                    .into_iter()
                    .map(|suppression| {
                        json!({
                            "site_id": suppression.site_id,
                            "scope": suppression.scope,
                            "reason": suppression.reason,
                            "created_at": suppression.created_at,
                        })
                    })
                    .collect(),
                None => Vec::new(),
            };
            Ok((!sends.is_empty() || !suppressions.is_empty())
                .then(|| json!({ "sends": sends, "opens_and_clicks": events, "suppressions": suppressions })))
        })
    }

    /// Deletes what the log keeps about them, with their opens and clicks. Suppressions stay: they
    /// hold only a hash, and they're what keeps an address that unsubscribed or complained from
    /// being emailed if it comes back.
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            let mut theirs = models::Send::user_id.eq(user.id);
            if let Some(email) = user.verified_email() {
                theirs |= models::Send::address_hash.eq(sending::address_hash(&email));
            }
            models::Event::query()
                .filter(
                    models::Event::send_id.is_in(
                        models::Send::query()
                            .filter(theirs.clone())
                            .select_column(models::Send::id),
                    ),
                )
                .delete()
                .await?;
            models::Send::query().filter(theirs).delete().await?;
            Ok(())
        })
    }
}

impl MailHooks for Email {
    fn restyle_mail<'a>(
        &'a self,
        mail: &'a cms_kernel::support::core_mail::CoreMail,
    ) -> cms_kernel::modules::RestyleFuture<'a> {
        Box::pin(account_mail::restyle(mail))
    }

    fn mail_templates(&self) -> cms_kernel::modules::TemplatesFuture<'_> {
        Box::pin(template_mail::templates())
    }

    fn send_template<'a>(
        &'a self,
        mail: &'a cms_kernel::support::template_mail::TemplateMail,
    ) -> cms_kernel::modules::SendFuture<'a> {
        Box::pin(template_mail::send(mail))
    }
}

impl DashboardHooks for Email {
    /// Sends in the last week and how many bounced, for staff who see the log.
    fn dashboard(&self, user: &User) -> Option<Card> {
        let user = user.clone();
        Some(Box::pin(async move {
            if !user.can_do(MANAGE).await? {
                return Ok(None);
            }
            let week = admin::sends::week().await?;
            Ok((week["sent"].as_u64().unwrap_or(0) > 0).then_some(week))
        }))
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

/// Deletes each site's sending log entries, and opens and clicks kept per person, older than its setting (90 days by default); scheduled
/// with the kernel's `cms:prune`.
#[command("email:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let mut deleted = 0;
    for site in cms_kernel::support::sites::ids().await? {
        cms_kernel::support::sites::enter(site);
        let days = cms_kernel::modules::settings::of("email".to_owned())
            .await?
            .text("keep_days")
            .parse::<i64>()
            .unwrap_or(90)
            .clamp(7, 730);
        let before = (laravel::now() - days.days()).timestamp();
        models::Event::on_site()
            .filter(models::Event::created_at.lt(before))
            .delete()
            .await?;
        deleted += models::Send::on_site()
            .filter(models::Send::created_at.lt(before))
            .delete()
            .await?;
    }
    cms_kernel::support::sites::leave();

    console.info(format!("Deleted {deleted} old sending log entries."));
    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    if !config.section::<EmailConfig>().enabled {
        return;
    }
    let times = config.section::<ScheduleConfig>();
    if let Some(expression) = ScheduleConfig::when(&times.prune) {
        schedule
            .command("email:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
    schedule
        .command("email:bounces")
        .cron("*/10 * * * *")
        .on_one_runner()
        .without_overlapping();
}
