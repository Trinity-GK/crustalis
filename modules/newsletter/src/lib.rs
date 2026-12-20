//! A newsletter. Visitors sign up at `/newsletter` (or from a ```` ```newsletter ```` block) and
//! confirm by email (double opt-in); each email has a one-click unsubscribe link, which also puts
//! the address on the email module's suppression list. Staff with `newsletter.manage` tag
//! subscribers and write campaigns in Markdown into the email module's marketing templates under
//! Admin → Newsletter, for an audience (language, tags, sign-up source and date), preview and test
//! them, and send them now or at a set time, in rate-limited batches on the queue, with pause,
//! resume and cancel. Counts come from the email module's sending log; opens and clicks are tracked
//! as the site and the campaign choose. Importing and exporting subscribers needs
//! `newsletter.export` as well. See docs/features/newsletter.md.
//! Off with `NEWSLETTER_ENABLED=false`, removed with `npm run module:remove newsletter`.

pub mod admin;
pub mod audiences;
pub mod delivery;
pub mod mail;
pub mod members;
pub mod models;
pub mod site;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{
    AccountHooks, ChoicesFuture, Extensions, MailHooks, Module, SectionFuture, Setting, Task, escape,
};
use cms_kernel::support::i18n::{self, Bundle};
use cms_module_pages::hooks::{Block, BlockInput, BlockType, Fields, PageHooks};

pub static MODULE: Newsletter = Newsletter;

pub struct Newsletter;

const SETTINGS: &[Setting] = &[
    Setting::toggle("offer_members", "Offer the newsletter to members").help(
        "An unticked box on the sign-up form and a switch on the profile page. Members get it once their address is confirmed.",
    ),
    Setting::choice(
        "opt_in",
        "Sign-up",
        &[
            ("double", "Double opt-in: a confirmation email first"),
            ("single", "Single opt-in: subscribed at once"),
        ],
    )
    .help(
        "With single opt-in anyone can put any address on the list, and some countries (Germany, for one) expect double opt-in. Each subscriber's consent record says which it was.",
    ),
];

/// Subscribers and campaigns in the admin; grant it in Admin → Roles (admins hold it already).
pub const MANAGE: Permission = Permission::Module("newsletter.manage");
/// Importing and exporting the subscriber list, on top of `newsletter.manage`.
pub const EXPORT: Permission = Permission::Module("newsletter.export");

#[derive(Debug, Clone, Section)]
pub struct NewsletterConfig {
    /// Whether the module's pages are served.
    #[env("NEWSLETTER_ENABLED", default = true)]
    pub enabled: bool,
    /// Campaign emails sent per minute: each batch sends this many, then waits a minute.
    #[env("NEWSLETTER_PER_MINUTE", default = 60)]
    pub per_minute: u32,
}

/// The ```` ```newsletter ```` block: a card linking to the sign-up page, so it works without
/// JavaScript and the page stays cacheable.
const BLOCKS: &[Block] = &[Block {
    kind: "newsletter",
    render: render_block,
    classes: &[
        ("div", &["newsletter-block"]),
        ("p", &["newsletter-block-text"]),
        ("a", &["newsletter-button"]),
    ],
}];

/// ````markdown
/// ```newsletter
/// text: Get one email a month with what's new.
/// button: Subscribe
/// tag: monthly
/// ```
/// ````
///
/// `tag` gives people who sign up there a tag, if the site has a tag by that name.
fn render_block(source: &str) -> String {
    let fields = Fields::parse(source);
    let text = fields
        .get("text")
        .map(|text| format!(r#"<p class="newsletter-block-text">{}</p>"#, escape(text)))
        .unwrap_or_default();
    let button = fields
        .get("button")
        .map(str::to_owned)
        .unwrap_or_else(|| i18n::trans("Subscribe to the newsletter"));
    let tag = fields
        .get("tag")
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(|tag| {
            format!(
                "&amp;tag={}",
                percent_encoding::utf8_percent_encode(tag, percent_encoding::NON_ALPHANUMERIC)
            )
        })
        .unwrap_or_default();

    format!(
        r#"<div class="not-prose cms-block newsletter-block">{text}<p class="newsletter-block-text"><a class="newsletter-button" href="/newsletter?source=block{tag}">{}</a></p></div>"#,
        escape(&button)
    )
}

impl Module for Newsletter {
    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        use cms_kernel::support::sites::Scoped;
        &[
            Scoped::Site("subscriber", "newsletter_subscribers"),
            Scoped::Site("campaign", "newsletter_campaigns"),
            Scoped::Site("tag", "newsletter_tags"),
            Scoped::Site("saved_audience", "newsletter_audiences"),
        ]
    }

    fn name(&self) -> &'static str {
        "newsletter"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<NewsletterConfig>().enabled
    }

    /// Sign-ups; no page lists subscribers.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["newsletter_subscriber_tags", "newsletter_subscribers"]
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn MailHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/newsletter", site::create);
            route
                .post("/newsletter/subscriptions", site::store)
                .middleware(Throttle::per_minute(5).bucket("newsletter"));
            // Opening the link only asks; a click confirms, so mail scanners that open links can't
            // confirm an address someone else signed up.
            route.get("/newsletter/confirm/{token}", site::confirm_form);
            route
                .post("/newsletter/confirm/{token}", site::confirm)
                .middleware(Throttle::per_minute(10).bucket("newsletter-confirm"));
            route.get("/newsletter/unsubscribe/{token}", site::unsubscribe_form);
            // Mail apps send the one-click unsubscribe (RFC 8058) without a session or CSRF token;
            // the secret token in the address is what proves it came from the email.
            route
                .post("/newsletter/unsubscribe/{token}", site::unsubscribe)
                .middleware(Throttle::per_minute(10).bucket("newsletter-unsubscribe"))
                .without_middleware::<PreventRequestForgery>();
        }
        if role.serves_admin() {
            route
                .prefix("/admin/newsletter")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::subscribers::index);
                    route.delete("/subscribers/{subscriber}", admin::subscribers::destroy);
                    route.put("/subscribers/{subscriber}/tags", admin::subscriber_tags::update);
                    route
                        .get("/subscribers/export", admin::transfers::export)
                        .middleware(require_permission(EXPORT));
                    route
                        .post("/subscribers/import", admin::transfers::import)
                        .middleware(require_permission(EXPORT));

                    route.get("/campaigns", admin::campaigns::index);
                    route.get("/campaigns/create", admin::campaigns::create);
                    route
                        .post("/campaigns", admin::campaigns::store)
                        .middleware(precognitive);
                    route.get("/campaigns/{campaign}", admin::campaigns::show);
                    route.get("/campaigns/{campaign}/edit", admin::campaigns::edit);
                    route
                        .put("/campaigns/{campaign}", admin::campaigns::update)
                        .middleware(precognitive);
                    route.delete("/campaigns/{campaign}", admin::campaigns::destroy);
                    route.post("/campaigns/{campaign}/template", admin::campaign_templates::store);
                    route.post("/campaign-mjml", admin::campaign_mjml::store);
                    route.post("/campaigns/{campaign}/test", admin::deliveries::test);
                    route.post("/campaigns/{campaign}/delivery", admin::deliveries::store);
                    route.delete("/campaigns/{campaign}/delivery", admin::deliveries::destroy);
                    route.post("/campaigns/{campaign}/pause", admin::pauses::store);
                    route.delete("/campaigns/{campaign}/pause", admin::pauses::destroy);
                    route.post("/audience-count", admin::audience_counts::store);
                    route.post("/audiences", admin::audiences::store);
                    route.delete("/audiences/{saved_audience}", admin::audiences::destroy);

                    // `npm run make:resource -- … --module=newsletter` adds admin routes above this line.
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[
            (MANAGE, "Manage the newsletter"),
            (EXPORT, "Import and export newsletter subscribers"),
        ]
    }

    /// Their subscription, if their address is on the list, with its tags; with several sites, one
    /// per site, as `sites` (the first is also the section itself, as before there were several).
    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<NewsletterConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

impl AccountHooks for Newsletter {
    fn account_choices<'a>(&'a self, user: Option<&'a User>) -> ChoicesFuture<'a> {
        Box::pin(members::choices(user))
    }

    fn set_account_choice<'a>(&'a self, user: &'a User, key: &'a str, on: bool) -> Task<'a> {
        Box::pin(async move {
            match key {
                members::NEWS => members::choose(user, on).await,
                _ => Ok(()),
            }
        })
    }

    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let mut subscriptions = Vec::new();
            for subscriber in subscriptions_of(user).await? {
                subscriptions.push(json!({
                    "site_id": subscriber.site_id,
                    "email": subscriber.email,
                    "status": subscriber.status,
                    "source": subscriber.source,
                    "opt_in": subscriber.opt_in,
                    "locale": subscriber.locale,
                    "consented_at": subscriber.consented_at,
                    "confirmed_at": subscriber.confirmed_at,
                    "unsubscribed_at": subscriber.unsubscribed_at,
                    "tags": models::Tag::names_of(&subscriber).await?,
                }));
            }

            Ok(subscriptions.first().cloned().map(|mut first| {
                first["sites"] = json!(subscriptions);
                first
            }))
        })
    }

    /// Takes their address off every site's list, with its tags.
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            if let Some(email) = user.verified_email() {
                let theirs = models::Subscriber::query()
                    .filter(models::Subscriber::email.eq(email.as_str()))
                    .select_column(models::Subscriber::id);
                models::SubscriberTag::query()
                    .filter(models::SubscriberTag::subscriber_id.is_in(theirs))
                    .delete()
                    .await?;
                models::Subscriber::query()
                    .filter(models::Subscriber::email.eq(email))
                    .delete()
                    .await?;
            }
            Ok(())
        })
    }
}

impl MailHooks for Newsletter {
    fn mail_audiences(&self) -> cms_kernel::modules::AudiencesFuture<'_> {
        Box::pin(audiences::offered())
    }

    fn send_template<'a>(
        &'a self,
        mail: &'a cms_kernel::support::template_mail::TemplateMail,
    ) -> cms_kernel::modules::SendFuture<'a> {
        Box::pin(audiences::send(mail))
    }
}

impl PageHooks for Newsletter {
    fn blocks(&self) -> &'static [Block] {
        BLOCKS
    }

    fn block_types(&self) -> Vec<BlockType> {
        vec![
            BlockType::new("newsletter", "Newsletter sign-up")
                .icon("i-lucide-mail-plus")
                .field("text", "Text", BlockInput::Long)
                .field("button", "Button label", BlockInput::Text)
                .field("tag", "Tag", BlockInput::Text)
                .help("Gives people who sign up here this tag, if the site has a tag by that name."),
        ]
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
        && address.len() <= 255
}

/// The account address's subscriptions on every site, once it's confirmed (see
/// `User::verified_email`): accounts are shared by the sites.
async fn subscriptions_of(user: &User) -> laravel::Result<Vec<models::Subscriber>> {
    match user.verified_email() {
        Some(email) => {
            models::Subscriber::query()
                .filter(models::Subscriber::email.eq(email))
                .order_by(models::Subscriber::site_id.asc())
                .get()
                .await
        }
        None => Ok(Vec::new()),
    }
}

/// Starts each site's campaigns whose time has come; every minute.
#[command("newsletter:send-scheduled")]
pub async fn send_scheduled(console: &mut Console) -> laravel::Result<()> {
    let mut started = 0;
    for site in cms_kernel::support::sites::ids().await? {
        cms_kernel::support::sites::enter(site);
        let due = models::Campaign::on_site()
            .filter(models::Campaign::status.eq("scheduled"))
            .filter(models::Campaign::scheduled_at.le(laravel::now().timestamp()))
            .get()
            .await?;
        for mut campaign in due {
            delivery::start(&mut campaign).await?;
            started += 1;
        }
    }
    cms_kernel::support::sites::leave();

    if started > 0 {
        console.info(format!("Started {started} scheduled campaigns."));
    }
    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    if !config.section::<NewsletterConfig>().enabled {
        return;
    }
    schedule
        .command("newsletter:send-scheduled")
        .cron("* * * * *")
        .on_one_runner()
        .without_overlapping();
}
